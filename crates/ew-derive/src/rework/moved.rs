// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a kept thing of the rework list hangs on beside its wires (doc 13 §3.5): the location of a device and the
//! device it sits on, the input a plug sits in, the ports a bus cable joins and the closure of a port. Each is compared
//! by the records, so that a renamed location, a new tag or another address is no move, and said in the words of the
//! state it stands in.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{
    BusPlug, Channel, ClosureKind, Connection, ConnectionKind, Device, Endpoint, SensorPosition,
    StructureNode,
};

use ew_l10n::Text;

use super::cabinet::Cabinet;
use super::reach::{End, Length, Run, reach};
use super::{
    LengthOf, PartKey, PointKey, Points, ReworkAction, ReworkChange, ReworkItem, ReworkSubject, cable_length,
    matched, part_key, part_name,
};
use crate::nets::CpRef;
use crate::plc::Slot;
use crate::q::Q;

/// The device another one sits on, and where on it, as a Change cell says it ("on -201M1, retracted").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Seat {
    /// Its tag; the port's label where it stands in one ("-201M1:A").
    pub on: String,
    /// Where on it.
    pub at: SeatAt,
}

/// Where on another device a device sits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SeatAt {
    /// Nothing more is said: a terminal on its strip, a device whose parts mount on their parent.
    Device,
    /// A sensor at a position of its cylinder; `None` for a mount without one.
    Sensor(Option<SensorPosition>),
    /// A valve or a plate at a valve position.
    Valve(u32),
    /// A module in a slot of its station.
    Slot(Slot),
    /// Anything screwed or pushed into one of its ports (doc 11 §2.8 rule 9).
    Port(CpRef),
}

/// The input a plug sits in: its address and the station's tag ("I0.3 at -201K1").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlugAt {
    /// The input's address, else its number on the module.
    pub input: String,
    /// The station's tag, else the module's.
    pub station: String,
}

/// What makes a core the same one in both states: its cable, its name and whether it is the shield.
type CoreKey = (Id<Device>, String, bool);

/// A core as a Change cell names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoreAt {
    /// The cable.
    pub device: Id<Device>,
    /// The cable's tag.
    pub cable: String,
    /// The core.
    pub core: String,
}

/// How a port is closed: the kind, and the part's number where one is set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Closed {
    /// A plug, a silencer, blanked.
    pub kind: ClosureKind,
    /// The part's number.
    pub part: Option<String>,
}

/// An end of a bus cable.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BusEnd {
    /// The node.
    pub at: EndpointKey,
    /// The device whose port it is.
    pub device: Option<Id<Device>>,
    /// The port's interface; empty where the end is no port of a device.
    pub port: String,
    /// The end as the bus lists name it (`-201U1:X1`); empty at a branch.
    pub text: String,
}

/// A bus line as the fitter lays it: a cable between two ports.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BusCable {
    /// The line's connection.
    pub id: Id<Connection>,
    /// The cable that carries it, where it has one of its own.
    pub cable: Option<Id<Device>>,
    /// Its two ends.
    pub ends: [BusEnd; 2],
    /// The number of the plug's part at each end.
    pub plugs: [Option<String>; 2],
}

/// What `d` sits on, and where on it.
pub(super) fn seat(q: &Q, d: Id<Device>) -> Option<(Id<Device>, SeatAt)> {
    if let Some(m) = crate::mount_of(q, d) {
        return Some((m.actuator, SeatAt::Sensor(m.at)));
    }
    let device = q.devices().get(d)?.clone();
    if let Some(t) = &device.aspects.terminal {
        return Some((t.strip, SeatAt::Device));
    }
    if crate::fluid::in_module_row(&device)
        && let Some(station) = crate::station_of(q, d).filter(|s| *s != d)
        && let Some(slot) = crate::plc::module_slot(q, d)
    {
        return Some((station, SeatAt::Slot(slot)));
    }
    if let Some(parent) = device.parent {
        if let Some(position) = device.position
            && crate::fluid::valve_positions(q, parent).is_some()
        {
            return Some((parent, SeatAt::Valve(position)));
        }
        let on_parent = matches!(
            crate::layout::on_what(q, d),
            Some(crate::layout::OnWhat::Parent(..))
        );
        if on_parent {
            return Some((parent, SeatAt::Device));
        }
    }
    let port = crate::mounted_port(q, d)?;
    Some((crate::port_device(q, port)?, SeatAt::Port(port)))
}

/// Where `d` sits on another device, in the words of `q`; `None` for one that does not.
pub(super) fn seat_words(cabinet: &Cabinet<'_>, q: &Q, d: Id<Device>) -> Option<Seat> {
    let (on, at) = seat(q, d)?;
    let name = cabinet.names(q);
    let on = match at {
        SeatAt::Port(port) => crate::cp_label_with(q, port, &name),
        _ => name(on, None),
    };
    Some(Seat { on, at })
}

/// The rank of `module` among the modules of its station that both states hold: a module put in before it shifts its
/// slot, and nobody moves it for that.
fn kept_rank(q: &Q, other: &Q, module: Id<Device>, station: Id<Device>) -> Option<usize> {
    let cfg = (q.devices().get(station)?.aspects.plc_station.as_ref())?.config_project;
    q.get::<crate::plc::ModuleOrder>(cfg)
        .iter()
        .filter(|m| m.station == station && other.devices().get(m.module).is_some())
        .position(|m| m.module == module)
}

/// The move of a kept device to another device, or to another place on it; `None` where it sits as it did.
fn seat_change(
    cabinet: &Cabinet<'_>,
    base: &Q,
    now: &Q,
    points: &Points,
    d: Id<Device>,
) -> Option<ReworkChange> {
    let (was, is) = (seat(base, d), seat(now, d));
    let same = match (&was, &is) {
        (Some((s, SeatAt::Slot(Slot::Positional(_)))), Some((t, SeatAt::Slot(Slot::Positional(_))))) => {
            s == t && kept_rank(base, now, d, *s) == kept_rank(now, base, d, *t)
        }
        (Some((s, SeatAt::Port(p))), Some((t, SeatAt::Port(q)))) => s == t && points.in_now(*p) == Some(*q),
        _ => was == is,
    };
    (!same).then(|| ReworkChange::Seat(seat_words(cabinet, base, d), seat_words(cabinet, now, d)))
}

/// The location of `d`: its node with the nodes above it, and as it is printed.
fn location(q: &Q, d: Id<Device>) -> (Vec<Id<StructureNode>>, String) {
    use ew_rds::{Aspect, RdsSyntax};
    let structure = q.get::<crate::StructureOf>(d);
    let mut nodes = Vec::new();
    let mut at = structure.node(Aspect::Location);
    while let Some(n) = at.filter(|n| !nodes.contains(n)) {
        nodes.push(n);
        at = q.structure_nodes().get(n).and_then(|x| x.parent);
    }
    let printed = structure.render_aspect(Aspect::Location, &RdsSyntax::default());
    (nodes, printed)
}

/// The move of a kept device to another location. A cable lies between two, so its ends say where; what sits on a
/// device that moved, or belongs to it, goes along with it and has no row of its own.
fn location_change(base: &Q, now: &Q, d: Id<Device>) -> Option<ReworkChange> {
    let device = now.devices().get(d)?.clone();
    if device.aspects.cable.is_some() || crate::short_tag(now, d).is_empty() {
        return None;
    }
    let (was, is) = (location(base, d), location(now, d));
    if was.0 == is.0 {
        return None;
    }
    let holder = seat(now, d).map(|(on, _)| on).or(device.parent);
    let along = holder.is_some_and(|h| {
        base.devices().get(h).is_some() && location(base, h).0 == was.0 && location(now, h).0 == is.0
    });
    let printed = |s: String| (!s.is_empty()).then_some(s);
    (!along).then(|| ReworkChange::Location(printed(was.1), printed(is.1)))
}

/// Where the kept device `d` goes: to another location, to another device, to another place on it.
pub(super) fn moves(
    cabinet: &Cabinet<'_>,
    base: &Q,
    now: &Q,
    points: &Points,
    d: Id<Device>,
) -> impl Iterator<Item = ReworkChange> + use<> {
    (location_change(base, now, d).into_iter()).chain(seat_change(cabinet, base, now, points, d))
}

/// The closed ports of `d`, each with how it is closed.
fn closures(q: &Q, now: &Q, d: Id<Device>) -> BTreeMap<CpRef, (ClosureKind, Option<PartKey>)> {
    let mut out = BTreeMap::new();
    for f in q.idx().functions_of_device(d) {
        for o in (q.functions().get(f)).iter().flat_map(|x| x.cp_overrides.iter()) {
            if let Some(c) = &o.closure {
                let part = c.part.as_ref().and_then(|p| part_key(q, now, p));
                out.insert(CpRef::new(f, o.idx), (c.kind.clone(), part));
            }
        }
    }
    out
}

/// The ports of the kept device `d` that are closed another way, closed now or opened.
pub(super) fn closure_changes(
    cabinet: &Cabinet<'_>,
    base: &Q,
    now: &Q,
    points: &Points,
    d: Id<Device>,
) -> Vec<ReworkChange> {
    let was: BTreeMap<PointKey, _> = closures(base, now, d)
        .into_iter()
        .map(|(p, c)| (points.key(p.key(), true), c))
        .collect();
    let is: BTreeMap<PointKey, _> = closures(now, now, d)
        .into_iter()
        .map(|(p, c)| (points.key(p.key(), false), c))
        .collect();
    let ports: BTreeSet<&PointKey> = was.keys().chain(is.keys()).collect();
    let words = |c: Option<&(ClosureKind, Option<PartKey>)>| {
        c.map(|(kind, part)| Closed {
            kind: kind.clone(),
            part: part.as_ref().map(|k| k.0.clone()),
        })
    };
    ports
        .into_iter()
        .filter(|p| was.get(p) != is.get(p))
        .map(|p| {
            // A port that went with its pin or function is named as the release has it.
            let at = match *p {
                PointKey::Now(EndpointKey::Cp(f, i)) => {
                    crate::cp_label_with(now, CpRef::new(f, i), &cabinet.names(now))
                }
                PointKey::BaseOnly(cp) => crate::cp_label_with(base, cp, &cabinet.names(base)),
                PointKey::Now(EndpointKey::Junction(_)) => String::new(),
            };
            ReworkChange::Closure(at, words(was.get(p)), words(is.get(p)))
        })
        .collect()
}

/// By device, the channels a plug of it sits in: a channel whose target a person named and at whose pin no wire
/// lands. A wired channel's target is a statement about the wiring, whose wires have their rows; a channel inside the
/// target's own station (a valve's on its terminal) has no plug.
fn plugs(q: &Q) -> BTreeMap<Id<Device>, BTreeSet<Id<Channel>>> {
    let mut out: BTreeMap<Id<Device>, BTreeSet<Id<Channel>>> = BTreeMap::new();
    for (id, c) in q.table::<Channel>().iter() {
        let Some(d) = c.target.and_then(|f| q.functions().get(f)?.device) else {
            continue;
        };
        let inside = crate::station_of(q, d).is_some_and(|s| crate::station_of(q, c.module) == Some(s));
        let wired = matches!(&c.binding, Some(Endpoint::Cp(f, idx))
            if (q.idx().connected_cps_of_function(*f).into_iter())
                .any(|(i, conns)| i == *idx && !conns.is_empty()));
        if crate::is_fitted(q, d) && !inside && !wired {
            out.entry(d).or_default().insert(id);
        }
    }
    out
}

/// The input `channel` in the words of `q`.
fn plug_at(cabinet: &Cabinet<'_>, q: &Q, channel: Id<Channel>) -> Option<PlugAt> {
    let c = q.table::<Channel>().get(channel)?.clone();
    let station = crate::station_of(q, c.module).unwrap_or(c.module);
    Some(PlugAt {
        input: crate::channel_address_text(q, channel).unwrap_or_else(|| (c.number + 1).to_string()),
        station: cabinet.tag(q, station),
    })
}

/// The plugs between the two states: one that goes to another input, one pulled out and one put in, also those of a
/// device that is gone or new, as its wires have their rows, and one that stays while its device or its input stands
/// elsewhere: its lead must be shown to reach.
pub(super) fn plug_work(cabinet: &Cabinet<'_>, base: &Q, now: &Q) -> Vec<ReworkItem> {
    let (was, is) = (plugs(base), plugs(now));
    let all: BTreeSet<Id<Device>> = was.keys().chain(is.keys()).copied().collect();
    let mut devices: Vec<(ew_mltext::NaturalKey, Id<Device>)> = all
        .into_iter()
        .map(|d| {
            let q = if is.contains_key(&d) { now } else { base };
            (ew_mltext::natural_key(&crate::short_tag(q, d)), d)
        })
        .collect();
    devices.sort();
    let none = BTreeSet::new();
    let mut out = Vec::new();
    for (_, d) in devices {
        let (b, a) = (was.get(&d).unwrap_or(&none), is.get(&d).unwrap_or(&none));
        let (mut from, mut to) = (b.difference(a), a.difference(b));
        loop {
            let (x, y) = (from.next(), to.next());
            let action = match (x, y) {
                (Some(_), Some(_)) => ReworkAction::MovePlug,
                (Some(_), None) => ReworkAction::Unplug,
                (None, Some(_)) => ReworkAction::PlugIn,
                (None, None) => break,
            };
            let change = ReworkChange::Plug(
                x.and_then(|c| plug_at(cabinet, base, *c)),
                y.and_then(|c| plug_at(cabinet, now, *c)),
            );
            let mut item = ReworkItem::new(action, ReworkSubject::Device(d), vec![change]);
            // Its lead must reach the other input, and has no length in the project.
            if action == ReworkAction::MovePlug {
                item.reasons
                    .push(super::ReworkReason::LengthUnknown(LengthOf::Cable));
            }
            out.push(item);
        }
        for c in b.intersection(a) {
            let module = now.table::<Channel>().get(*c).map(|x| x.module);
            let end = |d: Option<Id<Device>>| {
                let tag = d.map(|d| cabinet.tag(now, d)).unwrap_or_default();
                End {
                    device: d,
                    function: None,
                    name: Text::bare(tag),
                }
            };
            let run = Run {
                of: LengthOf::Cable,
                ends: &[end(Some(d)), end(module)],
                landed: &[],
                way: None,
                was: Length::Unknown,
                is: Length::Unknown,
            };
            let reach = reach(cabinet, &run);
            if let Some(action) = reach.action(ReworkAction::CheckLength, None) {
                let mut item = ReworkItem::new(action, ReworkSubject::Device(d), Vec::new());
                item.reasons = reach.moved;
                item.reasons.extend(reach.why);
                out.push(item);
            }
        }
    }
    out
}

/// The core a wire runs over: the cable, the core and whether it is the shield, and its words; `None` for a wire of its
/// own.
pub(super) fn core_of(
    q: &Q,
    wire: &crate::wires::PhysicalWire,
    name: &crate::Naming,
) -> Option<(CoreKey, CoreAt)> {
    let c = q.table::<ew_schema::Conductor>().get(wire.core?)?.clone();
    let core = c.core.as_str().to_owned();
    let words = CoreAt {
        device: c.cable,
        cable: name(c.cable, None),
        core: core.clone(),
    };
    Some(((c.cable, core, c.shield), words))
}

/// The bus cables of a state, in the order of their cables' tags, then by line.
pub(super) fn bus_cables(cabinet: &Cabinet<'_>, q: &Q) -> Vec<BusCable> {
    let name = cabinet.names(q);
    let end = |e: &Endpoint| -> Option<BusEnd> {
        let at = EndpointKey::of(e)?;
        let function = match at {
            EndpointKey::Cp(f, _) => q.functions().get(f).cloned(),
            EndpointKey::Junction(_) => None,
        };
        let device = function.as_ref().and_then(|f| f.device);
        Some(BusEnd {
            at,
            device,
            port: (function.as_ref().filter(|_| device.is_some()))
                .and_then(|f| f.bus_port.as_ref())
                .map(|p| p.interface.to_string())
                .unwrap_or_default(),
            text: function
                .map(|f| crate::bus_end_label(q, f.id, &name))
                .unwrap_or_default(),
        })
    };
    let plug = |p: &Option<Box<BusPlug>>| part_name(q, &p.as_ref()?.part);
    let mut out: Vec<(ew_mltext::NaturalKey, BusCable)> = Vec::new();
    for (id, c) in q.connections().iter() {
        let ConnectionKind::Bus(line) = &c.kind else {
            continue;
        };
        // A line whose cable is not fitted is not there, and a plug that is out is not on it.
        let Some(there) = crate::bom::plugs_there(q, c) else {
            continue;
        };
        let (Some(a), Some(b)) = (end(&c.a), end(&c.b)) else {
            continue;
        };
        let tag = line.cable.map(|d| crate::short_tag(q, d)).unwrap_or_default();
        let bus = BusCable {
            id,
            cable: line.cable,
            ends: [a, b],
            plugs: [
                plug(&line.plug_a).filter(|_| there[0]),
                plug(&line.plug_b).filter(|_| there[1]),
            ],
        };
        out.push((ew_mltext::natural_key(&tag), bus));
    }
    out.sort_by(|(k, x), (l, y)| (k, x.id).cmp(&(l, y.id)));
    out.into_iter().map(|(_, b)| b).collect()
}

/// The two ends of a bus line, each with the device whose port it is.
pub(super) fn bus_ends(b: &BusCable) -> Vec<End> {
    (b.ends.iter())
        .map(|e| End::at(e.at, e.device, Text::bare(crate::text::bus_end(e))))
        .collect()
}

/// The bus cables between the two states (doc 13 §3.5), matched as the wires are, else a line gone and a new one that
/// the same cable carries, or that no cable of its own carries and that keep one end: one gone (Pull bus cable), one new
/// (Add bus cable), and a kept one whose end goes to another port (Move end) or takes another plug (Re-make end). A
/// line whose cable `items` takes out or puts in is that cable's row, which then says between which ports, and so is one
/// that must be shown to reach; a line without a cable of its own says that itself.
pub(super) fn bus_work(
    cabinet: &Cabinet<'_>,
    base: &Q,
    now: &Q,
    points: &Points,
    items: &mut Vec<ReworkItem>,
) {
    let (before, after) = (bus_cables(cabinet, base), bus_cables(cabinet, now));
    let bus_ends_key = |b: &BusCable, before: bool| {
        let mut ends = [points.key(b.ends[0].at, before), points.key(b.ends[1].at, before)];
        ends.sort();
        ends
    };
    let same = |b: EndpointKey, a: EndpointKey| points.key(b, true) == points.key(a, false);
    let (mut kept, mut gone, mut new) = (Vec::new(), Vec::new(), Vec::new());
    for p in matched(
        &before,
        &after,
        |b| b.id,
        |b| bus_ends_key(b, true),
        |b| bus_ends_key(b, false),
    ) {
        match (p.before, p.after) {
            // A line laid with another cable: the one comes out, the other goes in.
            (Some(b), Some(a)) if b.cable != a.cable && b.cable.is_some() && a.cable.is_some() => {
                gone.push(b);
                new.push(a);
            }
            (Some(b), Some(a)) => kept.push((b, a)),
            (Some(b), None) => gone.push(b),
            (None, Some(a)) => new.push(a),
            (None, None) => {}
        }
    }
    new.retain(|a| {
        let one_end = |b: &BusCable| b.ends.iter().any(|x| a.ends.iter().any(|y| same(x.at, y.at)));
        let found = (gone.iter()).position(|b| b.cable == a.cable && (b.cable.is_some() || one_end(b)));
        if let Some(i) = found {
            kept.push((gone.remove(i), a));
        }
        found.is_none()
    });
    let mut lay = |action, of_cable, b: &BusCable, goes_in: bool| {
        // The plugs of a line that goes in or comes out, each at its end.
        let plugs: Vec<ReworkChange> = (b.ends.iter().zip(&b.plugs))
            .filter_map(|(e, p)| {
                let p = p.clone()?;
                let (was, is) = if goes_in { (None, Some(p)) } else { (Some(p), None) };
                Some(ReworkChange::BusPlug(Box::new(e.clone()), was, is))
            })
            .collect();
        let cable = items.iter_mut().find(|i| {
            // A cable drawn or deleted has its label's row, one fitted again or no longer its device's.
            let of = match &i.subject {
                ReworkSubject::Label(_, t) => t.device(),
                ReworkSubject::Device(d) => Some(*d),
                _ => None,
            };
            i.action == of_cable && b.cable.is_some() && of == b.cable
        });
        match cable {
            Some(i) => {
                i.changes.push(ReworkChange::BusBetween(Box::new(b.ends.clone())));
                i.changes.extend(plugs);
            }
            None => items.push(ReworkItem::new(
                action,
                ReworkSubject::Bus(Box::new(b.clone())),
                plugs,
            )),
        }
    };
    for b in gone {
        lay(ReworkAction::PullBus, ReworkAction::RemoveCable, b, false);
    }
    for a in new {
        lay(ReworkAction::AddBus, ReworkAction::AddCable, a, true);
    }
    for (b, a) in kept {
        // An end is compared with the release's end at the same place of the line, else by the pairing that keeps one.
        let turned = same(b.ends[1].at, a.ends[0].at) || same(b.ends[0].at, a.ends[1].at);
        let (mut changes, mut later, mut landed) = (Vec::new(), Vec::new(), Vec::new());
        for (i, ea) in a.ends.iter().enumerate() {
            let was = if turned { 1 - i } else { i };
            let eb = &b.ends[was];
            if !same(eb.at, ea.at) {
                landed.push(Text::bare(crate::text::bus_end(ea)));
                changes.push(ReworkChange::BusEnd(Box::new([eb.clone(), ea.clone()])));
            }
            if b.plugs[was] != a.plugs[i] {
                later.push(ReworkChange::BusPlug(
                    Box::new(ea.clone()),
                    b.plugs[was].clone(),
                    a.plugs[i].clone(),
                ));
            }
        }
        changes.extend(later);
        let length = |q: &Q| a.cable.map_or(Length::Unknown, |c| cable_length(q, c));
        let reach = reach(
            cabinet,
            &Run {
                of: LengthOf::Cable,
                ends: &if a.cable.is_some() {
                    Vec::new()
                } else {
                    bus_ends(a)
                },
                landed: &landed,
                way: None,
                was: length(base),
                is: length(now),
            },
        );
        let own = changes.iter().map(super::action_of).min();
        if let Some(action) = reach.action(ReworkAction::ReplaceCable, own) {
            let mut item = ReworkItem::new(action, ReworkSubject::Bus(Box::new(a.clone())), changes);
            item.reasons = reach.moved;
            item.reasons.extend(reach.why);
            items.push(item);
        }
    }
}
