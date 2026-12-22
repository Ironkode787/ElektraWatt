// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid side (doc 11 §5.1, §5.2): `galleries(vt)`, the derived manifold galleries of a valve terminal;
//! `fluid_nets()`, the partition of the fluid CPs; `fluid_tubes()`, the physical tubes; and the tracked target of a
//! valve (`reached_device`, `tracked_target`, `tracked_process_tag`).
//!
//! A fluid net is a connected set of nodes (function CPs and junctions) joined by connections of kind `Fluid`, on
//! every page and across pages, by the gallery edges of every valve terminal, by the pairs of fluid interruption
//! points (an interruption point whose CP is a fluid port, FR-FLU-030) and by the `short` internal links of the
//! FnDefs of the functions it reaches (fittings, distribution blocks, bulkheads). Its ID is its minimum member CP ID,
//! as an electrical net's ([`NetId`]). A fluid line is no wire: it joins no electrical net ([`crate::joins_net`]
//! leaves it out). A CP that neither a fluid line nor a gallery reaches is in no fluid net.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, ContactKind, Device, DeviceKind, DeviceState, Discipline, FluidPortRole,
    FnDef, Function, FunctionKind, InternalKind, IpDirection, LengthSource, NumberSpec, StationRole,
    TubeSpec,
};
use ew_units::Nm;

use crate::nets::{CpRef, Dsu, NetId, ends};
use crate::query::{Policy, Query};
use crate::{FunctionCps, IpPairingQ, Q, driven_device};

/// Whether a discipline is a fluid one: pneumatic, vacuum or hydraulic.
pub fn is_fluid(d: &Discipline) -> bool {
    matches!(
        d,
        Discipline::Pneumatic | Discipline::Vacuum | Discipline::Hydraulic
    )
}

/// Whether the FnDef `def` is an in-line fitting: it has two fluid ports, in and out, both generic ones, as a flow
/// control, a check valve, a throttle, a coupling and a bulkhead have (a valve's, a cylinder's and an air-preparation
/// unit's ports have their roles; an air supply, a silencer and a plug have one port). The window's autoconnect never
/// joins two fittings: two set side by side are a row of branches, not one line (four flow controls placed in a
/// row were joined by tubes).
pub fn is_fitting(def: &FnDef) -> bool {
    let ports: Vec<_> = def.cps.iter().filter(|c| is_fluid(&c.discipline)).collect();
    ports.len() == 2
        && ports
            .iter()
            .all(|c| matches!(c.port_role, Some(FluidPortRole::Generic)))
}

/// Whether the FnDef `def` is a fitting that mounts in the port its line is drawn to (doc 11 §8.2): a fluid fitting
/// (its category `FluidFitting`, which connects or closes a line) with one fluid port, so that it closes the port it
/// stands in, as a silencer, a plug and an open exhaust do. Its line to that port is no tube ([`port_mounted`]).
pub fn mounts_in_port(def: &FnDef) -> bool {
    def.category.0.as_str() == "FluidFitting"
        && def.cps.iter().filter(|c| is_fluid(&c.discipline)).count() == 1
}

/// The end of the fluid line `c` on a fitting that mounts in the port its other end is on ([`mounts_in_port`]), when
/// the line has no tube of its own (no tube value set on it, no length typed, no number of one's own): such a line is the fitting screwed into
/// that port, no tube, so it is cut, marked and counted as none. `None` for every other line; a person who wants the
/// fitting away from the port on a tube gives the line a tube of its own. An interruption point is no port: a fitting
/// drawn behind one stands at the far end of the tube that continues there.
pub fn port_mounted(q: &Q, c: &Connection) -> Option<EndpointKey> {
    let ConnectionKind::Fluid(line) = &c.kind else {
        return None;
    };
    if !line.tube.is_empty()
        || line.length != LengthSource::Missing
        || matches!(c.number, NumberSpec::Frozen(_))
    {
        return None;
    }
    let (a, b) = ends(c)?;
    let fitting = |at: EndpointKey| {
        let EndpointKey::Cp(f, _) = at else {
            return false;
        };
        q.functions()
            .get(f)
            .and_then(|x| q.fndefs().get(x.def))
            .is_some_and(|d| mounts_in_port(&d.item))
    };
    let port = |at: EndpointKey| {
        let EndpointKey::Cp(f, _) = at else {
            return false;
        };
        !fitting(at)
            && !q
                .functions()
                .get(f)
                .is_some_and(|x| matches!(x.kind, FunctionKind::Ip(_)))
    };
    match (fitting(a), fitting(b)) {
        (true, false) if port(b) => Some(a),
        (false, true) if port(a) => Some(b),
        _ => None,
    }
}

/// The port the fitting `device` stands in ([`port_mounted`]): the other end of its line; `None` for a device that is
/// no such fitting.
pub fn mounted_port(q: &Q, device: Id<Device>) -> Option<EndpointKey> {
    q.connections().iter().find_map(|(_, c)| {
        let fitting = port_mounted(q, c)?;
        let EndpointKey::Cp(f, _) = fitting else {
            return None;
        };
        if q.functions().get(f)?.device != Some(device) {
            return None;
        }
        let (a, b) = ends(c)?;
        Some(if a == fitting { b } else { a })
    })
}

/// Whether a device is a valve terminal: a PLC station of role `valve_terminal` (doc 11 §3.2, FR-DEV-024).
pub fn is_valve_terminal(q: &Q, device: Id<Device>) -> bool {
    q.devices().get(device).is_some_and(|d| {
        d.aspects
            .plc_station
            .as_ref()
            .is_some_and(|s| s.role == StationRole::ValveTerminal)
    })
}

/// A valve's port on one side of EW-FL-012's role conflict (FR-FLU-032): a working port (2, 4) or an exhaust port (3,
/// 5). Joined to each other across two devices' valves with no valve between them, the two conflict; the rule and the
/// window's autoconnect (which never proposes such a join) read it here. A valve terminal's supply plate taps the
/// valves' galleries, so its ports are on their sides too (a valve below a loose plate must not have its working
/// port 4 joined to the plate's exhaust tap 5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValvePort {
    /// A working port, 2 or 4.
    Working,
    /// An exhaust port, 3 or 5.
    Exhaust,
}

impl ValvePort {
    /// The side of a CP of role `role` on the FnDef `def`, a valve's (contact kind `valve`) or a supply plate's (filed
    /// under `ValveTerminal`); `None` for any other port.
    pub fn of(def: &FnDef, role: Option<&FluidPortRole>) -> Option<ValvePort> {
        if def.contact_kind != ContactKind::Valve && !crate::is_supply_def(def) {
            return None;
        }
        match role? {
            FluidPortRole::Working2 | FluidPortRole::Working4 => Some(ValvePort::Working),
            FluidPortRole::Exhaust3 | FluidPortRole::Exhaust5 => Some(ValvePort::Exhaust),
            _ => None,
        }
    }

    /// Whether ports of these sides, on two devices' valves, conflict when joined: a working and an exhaust port.
    pub fn conflict(a: Option<ValvePort>, b: Option<ValvePort>) -> bool {
        matches!(
            (a, b),
            (Some(ValvePort::Working), Some(ValvePort::Exhaust))
                | (Some(ValvePort::Exhaust), Some(ValvePort::Working))
        )
    }
}

/// The open working ports of function `f` (EW-FL-001, FR-FLU-018): its CPs of role `working2` or `working4` that carry
/// no closure and whose fluid net has no other member, as (CP index, designation) in CP order.
pub fn open_working_ports(q: &Q, f: Id<Function>) -> Vec<(u16, String)> {
    let Some(func) = q.functions().get(f) else {
        return Vec::new();
    };
    let nets = q.get::<FluidNets>(());
    q.get::<FunctionCps>(f)
        .iter()
        .filter(|cp| {
            matches!(
                cp.port_role,
                Some(FluidPortRole::Working2 | FluidPortRole::Working4)
            )
        })
        .filter(|cp| {
            !func
                .cp_overrides
                .iter()
                .any(|o| o.idx == cp.idx && o.closure.is_some())
        })
        .filter(|cp| {
            nets.net_of(EndpointKey::Cp(f, cp.idx))
                .is_none_or(|n| n.members.len() < 2)
        })
        .map(|cp| (cp.idx, cp.designation.clone()))
        .collect()
}

/// The functions of a device on a FnDef of contact kind `valve`, in ID order.
pub fn valve_functions(q: &Q, device: Id<Device>) -> Vec<Id<Function>> {
    let functions = q.functions();
    let fndefs = q.fndefs();
    let mut out: Vec<Id<Function>> = q
        .idx()
        .functions_of_device(device)
        .filter(|f| {
            functions
                .get(*f)
                .and_then(|f| fndefs.get(f.def))
                .is_some_and(|d| d.item.contact_kind == ContactKind::Valve)
        })
        .collect();
    out.sort();
    out
}

/// The children of a device ordered by position, then ID (a child without a position last).
pub(crate) fn ordered_children(q: &Q, device: Id<Device>) -> Vec<Id<Device>> {
    let devices = q.devices();
    let mut out: Vec<(u32, Id<Device>)> = q
        .idx()
        .device_children(device)
        .map(|c| (devices.get(c).and_then(|d| d.position).unwrap_or(u32::MAX), c))
        .collect();
    out.sort();
    out.into_iter().map(|(_, c)| c).collect()
}

/// The galleries a manifold joins, in this order (doc 11 §5.2). The pilot gallery of an external pilot supply is not
/// derived: the `valve_terminal` aspect that would name it is not typed.
pub const GALLERIES: [FluidPortRole; 5] = [
    FluidPortRole::Supply1,
    FluidPortRole::Exhaust3,
    FluidPortRole::Exhaust5,
    FluidPortRole::PilotExhaust82,
    FluidPortRole::PilotExhaust84,
];

/// One segment of one gallery of a valve terminal: the CPs it joins, in manifold order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GallerySegment {
    /// The gallery, named by the role of the valve ports it joins.
    pub gallery: FluidPortRole,
    /// The joined CPs: the valves' ports of the gallery's role and the tapping ports of supply plates.
    pub members: Vec<EndpointKey>,
}

/// `galleries(vt)` (doc 11 §5.2, FR-FLU-026): the gallery segments of a valve terminal.
///
/// The slots are the terminal itself, then its children in position order, each followed by its own children in
/// position order (a module and its valves). Per gallery, a slot whose part's fluid section has an entry for the gallery with
/// `separates` closes the segment before it; a slot with a valve function joins that function's ports of the
/// gallery's role; a slot that taps the gallery (a supply plate, the terminal's own supply ports) joins the port it taps
/// it with ([`gallery_tap`]); every other slot (a module without fluid data, the CPX block) is transparent. Empty segments are
/// left out. Empty for a device that is no valve terminal ([`is_valve_terminal`]). Policy Memo.
#[derive(Debug)]
pub struct Galleries;

impl Query for Galleries {
    type Key = Id<Device>;
    type Value = Vec<GallerySegment>;
    const FAMILY: &'static str = "galleries";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Device>) -> Arc<Vec<GallerySegment>> {
        if !crate::is_fluid_terminal(q, *key) {
            return Arc::new(Vec::new());
        }
        // The terminal itself first: a terminal with a supply of its own (its part taps the galleries) feeds them from
        // its supply end.
        let mut slots: Vec<Id<Device>> = vec![*key];
        for c in ordered_children(q, *key) {
            slots.push(c);
            slots.extend(ordered_children(q, c));
        }
        let devices = q.devices();
        let parts = q.parts();
        let mut out = Vec::new();
        for g in GALLERIES {
            let mut segment: Vec<EndpointKey> = Vec::new();
            let mut close = |segment: &mut Vec<EndpointKey>| {
                if !segment.is_empty() {
                    out.push(GallerySegment {
                        gallery: g.clone(),
                        members: std::mem::take(segment),
                    });
                }
                segment.clear();
            };
            for s in &slots {
                let entry = devices.get(*s).and_then(|d| {
                    d.parts.iter().find_map(|u| {
                        let fluid = parts.get(u.part.copy)?.item.sections.fluid.as_ref()?;
                        fluid.galleries.iter().find(|e| e.gallery == g).cloned()
                    })
                });
                if entry.as_ref().is_some_and(|e| e.separates) {
                    close(&mut segment);
                }
                let valves = valve_functions(q, *s);
                if !valves.is_empty() {
                    for f in valves {
                        for cp in q.get::<FunctionCps>(f).iter() {
                            if cp.port_role.as_ref() == Some(&g) {
                                segment.push(EndpointKey::Cp(f, cp.idx));
                            }
                        }
                    }
                } else if let Some((f, idx)) = gallery_tap(q, *s, &g) {
                    segment.push(EndpointKey::Cp(f, idx));
                }
            }
            close(&mut segment);
        }
        Arc::new(out)
    }
}

/// The port of `device` that taps gallery `gallery` of the valve terminal it belongs to: its fluid port of the gallery's
/// role, where a part of it says that it taps the gallery (`fluid.galleries[].tap`), or, where no part of it says what it
/// taps, of its supply function ([`crate::is_supply_def`]: a supply plate, a terminal's own supply ports). The port is
/// known by its role: a maker names his ports as he likes. The name the part gives the tap decides only where no port
/// has the role.
pub fn gallery_tap(q: &Q, device: Id<Device>, gallery: &FluidPortRole) -> Option<(Id<Function>, u16)> {
    let (functions, fndefs, parts) = (q.functions(), q.fndefs(), q.parts());
    let dev = q.devices().get(device)?;
    let sections = dev
        .parts
        .iter()
        .filter_map(|u| parts.get(u.part.copy)?.item.sections.fluid.as_ref());
    let taps: Vec<_> = (sections.flat_map(|f| &f.galleries))
        .filter_map(|e| Some((&e.gallery, e.tap.as_ref()?)))
        .collect();
    let tap = taps.iter().find(|(g, _)| *g == gallery).map(|(_, tap)| *tap);
    let supply = |f: Id<Function>| {
        taps.is_empty()
            && (functions.get(f).and_then(|f| fndefs.get(f.def)))
                .is_some_and(|d| crate::is_supply_def(&d.item))
    };
    (crate::ports_of_role(q, device, |r| r == Some(gallery)).into_iter())
        .find(|(f, _)| tap.is_some() || supply(*f))
        .or_else(|| {
            let tap = tap?;
            (crate::ports_of_role(q, device, |_| true).into_iter())
                .find(|(f, idx)| crate::base_cp_designation(q, *f, *idx).as_deref() == Some(tap.as_str()))
        })
}

/// The interruption point of a fluid port: a function of kind `ip` whose CP is a fluid port.
fn fluid_ip_cp(q: &Q, f: Id<Function>) -> Option<CpRef> {
    let func = q.functions().get(f)?;
    if !matches!(func.kind, FunctionKind::Ip(_)) {
        return None;
    }
    let cps = q.get::<FunctionCps>(f);
    let cp = cps.first()?;
    is_fluid(&cp.discipline).then(|| CpRef::new(f, cp.idx))
}

/// One fluid net.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FluidNet {
    /// The net ID (minimum member CP ID).
    pub id: NetId,
    /// The members in node order.
    pub members: Vec<EndpointKey>,
    /// The fluid connections of the net, in ID order.
    pub connections: Vec<Id<Connection>>,
}

/// The value of [`FluidNets`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FluidPartition {
    /// The nets in ID order.
    pub nets: Vec<FluidNet>,
    net_of: BTreeMap<EndpointKey, usize>,
}

impl FluidPartition {
    /// The fluid net of a node; `None` when no fluid line reaches it.
    pub fn net_of(&self, at: EndpointKey) -> Option<&FluidNet> {
        self.net_of.get(&at).map(|&i| &self.nets[i])
    }
}

/// `fluid_nets()`: the fluid partition of the project (doc 11 §5.1). Policy Memo.
#[derive(Debug)]
pub struct FluidNets;

impl Query for FluidNets {
    type Key = ();
    type Value = FluidPartition;
    const FAMILY: &'static str = "fluid_nets";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<FluidPartition> {
        let mut dsu = Dsu::default();
        let mut via: BTreeMap<EndpointKey, BTreeSet<Id<Connection>>> = BTreeMap::new();
        for (id, c) in q.connections().iter() {
            if !matches!(c.kind, ConnectionKind::Fluid(_)) {
                continue;
            }
            let Some((a, b)) = ends(c) else { continue };
            let (ia, ib) = (dsu.node(a), dsu.node(b));
            dsu.union(ia, ib);
            via.entry(a).or_default().insert(id);
            via.entry(b).or_default().insert(id);
        }
        // The gallery edges of every valve terminal: one star per segment.
        let mut terminals: Vec<Id<Device>> = q
            .devices()
            .ids()
            .filter(|d| crate::is_fluid_terminal(q, *d))
            .collect();
        terminals.sort();
        for vt in terminals {
            for segment in q.get::<Galleries>(vt).iter() {
                let Some((first, rest)) = segment.members.split_first() else {
                    continue;
                };
                let root = dsu.node(*first);
                for m in rest {
                    let i = dsu.node(*m);
                    dsu.union(root, i);
                }
            }
        }
        // The pairs of fluid interruption points that a line reaches.
        let reached: BTreeSet<Id<Function>> = via
            .keys()
            .filter_map(|k| match k {
                EndpointKey::Cp(f, _) => Some(*f),
                EndpointKey::Junction(_) => None,
            })
            .collect();
        let pairing = q.get::<IpPairingQ>(());
        for f in &reached {
            let Some(cp) = fluid_ip_cp(q, *f) else { continue };
            for p in pairing.partners(*f) {
                if let Some(other) = fluid_ip_cp(q, *p) {
                    let (a, b) = (
                        dsu.node(EndpointKey::Cp(cp.function, cp.idx)),
                        dsu.node(EndpointKey::Cp(other.function, other.idx)),
                    );
                    dsu.union(a, b);
                }
            }
        }
        // The `short` internal links of the FnDefs of the functions a line reaches.
        let functions = q.functions();
        let fndefs = q.fndefs();
        for f in &reached {
            let Some(def) = functions.get(*f).and_then(|x| fndefs.get(x.def)) else {
                continue;
            };
            let cps = q.get::<FunctionCps>(*f);
            let fluid_cp = |i: u16| cps.iter().any(|c| c.idx == i && is_fluid(&c.discipline));
            for link in &def.item.internal {
                if link.kind == InternalKind::Short && fluid_cp(link.a) && fluid_cp(link.b) {
                    let (a, b) = (
                        dsu.node(EndpointKey::Cp(*f, link.a)),
                        dsu.node(EndpointKey::Cp(*f, link.b)),
                    );
                    dsu.union(a, b);
                }
            }
        }
        let mut nets: Vec<FluidNet> = dsu
            .groups()
            .into_iter()
            .filter_map(|members| {
                let id = NetId::of(members.iter().copied())?;
                let connections: BTreeSet<Id<Connection>> = members
                    .iter()
                    .flat_map(|m| via.get(m).into_iter().flatten().copied())
                    .collect();
                Some(FluidNet {
                    id,
                    members,
                    connections: connections.into_iter().collect(),
                })
            })
            .collect();
        nets.sort_by(|x, y| x.id.cmp(&y.id).then_with(|| x.members[0].cmp(&y.members[0])));
        let mut net_of = BTreeMap::new();
        for (i, n) in nets.iter().enumerate() {
            for m in &n.members {
                net_of.insert(*m, i);
            }
        }
        Arc::new(FluidPartition { nets, net_of })
    }
}

/// The device and its parent chain (doc 11 §3.3: a valve never drives the terminal that holds it); a cycle
/// (EW-INV-009) ends the walk.
pub fn parent_chain(q: &Q, device: Id<Device>) -> Vec<Id<Device>> {
    let devices = q.devices();
    let mut out = vec![device];
    let mut at = device;
    while let Some(p) = devices.get(at).and_then(|d| d.parent) {
        if out.contains(&p) {
            break;
        }
        out.push(p);
        at = p;
    }
    out
}

/// Whether a function is a passive in-line component: no valve, but a switching model (a throttle, a check valve, a
/// filter, a quick-exhaust valve), whose paths the medium crosses.
fn passive(q: &Q, f: Id<Function>) -> bool {
    q.functions()
        .get(f)
        .and_then(|x| q.fndefs().get(x.def))
        .is_some_and(|d| d.item.contact_kind != ContactKind::Valve && d.item.valve_model.is_some())
}

/// The fluid nodes the medium reaches from `start` (doc 11 §3.3 item 2, §4.2 N-FL-4), the one walk of the tracked
/// target and of normaliser N-FL-4: the members of the fluid nets of `start`, and on through each passive in-line
/// component ([`passive`]: a throttle, a check valve, a quick-exhaust valve) along its model's paths to its ports that
/// are no exhaust (a quick-exhaust valve's silencer is no driven device); with `both_ways` a path is crossed against
/// its flow as well (N-FL-4 walks from either end of a new line). A component of a device in `skip` (the valve's own
/// parent chain) is not crossed. Each reached net's members once, in walk order.
pub fn fluid_reach(
    q: &Q,
    start: impl IntoIterator<Item = EndpointKey>,
    skip: &[Id<Device>],
    both_ways: bool,
) -> Vec<EndpointKey> {
    let functions = q.functions();
    let nets = q.get::<FluidNets>(());
    let mut queue: VecDeque<EndpointKey> = start.into_iter().collect();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut out: Vec<EndpointKey> = Vec::new();
    while let Some(at) = queue.pop_front() {
        let Some(net) = nets.net_of(at) else {
            continue;
        };
        if !seen.insert(net.id) {
            continue;
        }
        for m in &net.members {
            out.push(*m);
            let EndpointKey::Cp(g, idx) = *m else { continue };
            let skipped = functions
                .get(g)
                .and_then(|g| g.device)
                .is_none_or(|d| skip.contains(&d));
            if skipped || !passive(q, g) {
                continue;
            }
            let cps = q.get::<FunctionCps>(g);
            let exhaust = |to: u16| {
                cps.iter().any(|c| {
                    c.idx == to
                        && matches!(
                            c.port_role,
                            Some(
                                FluidPortRole::Exhaust3
                                    | FluidPortRole::Exhaust5
                                    | FluidPortRole::PilotExhaust82
                                    | FluidPortRole::PilotExhaust84
                            )
                        )
                })
            };
            queue.extend(
                crate::fluid_media::paths_from(q, g, idx, both_ways)
                    .into_iter()
                    .filter(|to| !exhaust(*to))
                    .map(|to| EndpointKey::Cp(g, to)),
            );
        }
    }
    out
}

/// `reached_device(valve)` (doc 11 §3.3): the single device, other than the valve and its parent chain,
/// with a CP in a fluid net of one of the valve's working ports (`working2`, `working4`), crossing passive in-line
/// components ([`passive`]: a throttle does not end the path to the cylinder behind it) along the paths of their
/// models to a port that is no exhaust, and in-line fittings ([`is_fitting`]: a bulkhead), whose net goes on through
/// their `short`; `None` when there is no such device or more than one. Cold.
pub fn reached_device(q: &Q, valve: Id<Device>) -> Option<Id<Device>> {
    let chain = parent_chain(q, valve);
    let functions = q.functions();
    let mut start: Vec<EndpointKey> = Vec::new();
    for f in q.idx().functions_of_device(valve) {
        for cp in q.get::<FunctionCps>(f).iter() {
            if matches!(
                cp.port_role,
                Some(FluidPortRole::Working2 | FluidPortRole::Working4)
            ) {
                start.push(EndpointKey::Cp(f, cp.idx));
            }
        }
    }
    let mut reached: Vec<Id<Device>> = Vec::new();
    for m in fluid_reach(q, start, &chain, false) {
        let EndpointKey::Cp(g, _) = m else { continue };
        let Some(d) = functions.get(g).and_then(|g| g.device) else {
            continue;
        };
        // An in-line fitting (a bulkhead in the cabinet's wall) is no driven device: its `short` joins the net on its
        // far side to this one ([`FluidNets`]), so the device behind it is reached; a passive component is crossed.
        let fitting = functions
            .get(g)
            .and_then(|x| q.fndefs().get(x.def))
            .is_some_and(|x| is_fitting(&x.item));
        if !chain.contains(&d) && !passive(q, g) && !fitting && !reached.contains(&d) {
            reached.push(d);
        }
    }
    match reached.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// `tracked_target(valve)` (doc 11 §3.3): the device the valve's `drives` link names
/// ([`driven_device`]), else its [`reached_device`], else none.
pub fn tracked_target(q: &Q, valve: Id<Device>) -> Option<Id<Device>> {
    driven_device(q, valve).or_else(|| reached_device(q, valve))
}

/// What one valve position of a module holds (doc 11 §5.6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ValveSlot {
    /// A child with a function on a FnDef of contact kind `valve`, in its state.
    Valve {
        /// The valve.
        device: Id<Device>,
        /// Its state.
        state: DeviceState,
    },
    /// A child of kind `blanking_plate`.
    Blank {
        /// The plate.
        device: Id<Device>,
    },
    /// Nothing.
    Empty,
}

/// The value of [`ValveSlots`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ValveSlotsV {
    /// The position count n (`plc.positions.count`).
    pub count: u16,
    /// Position p is `slots[p - 1]`, for p in 1 … n.
    pub slots: Vec<ValveSlot>,
    /// The children at a position that another child (of lower ID) holds: (position, child), in that order.
    pub second: Vec<(u32, Id<Device>)>,
    /// The children at a position outside 1 … n: (position, child), in that order.
    pub outside: Vec<(u32, Id<Device>)>,
}

/// The position count of a module ([`PositionCount::own`] of [`valve_count`]); `None` for a device without (no
/// module).
pub fn valve_positions(q: &Q, module: Id<Device>) -> Option<u16> {
    valve_count(q, module).map(|c| c.own)
}

/// The count of positions of a module or valve terminal (doc 11 §3.2 rule 1), read by [`position_count`] from the
/// model; `None` for a device without (no module).
pub fn valve_count(q: &Q, module: Id<Device>) -> Option<PositionCount> {
    let dev = q.devices().get(module)?;
    let parts = q.parts();
    position_count(dev, |i| {
        dev.parts
            .get(i)
            .and_then(|u| parts.get(u.part.copy))
            .map(|c| PartPositions::of(&c.item))
            .unwrap_or_default()
    })
}

/// What a part says of the positions of a valve terminal or module made from it (doc 11 §3.2): its
/// `fluid.positions`, its `plc.positions.count` and its `fluid.position_range`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PartPositions {
    /// `fluid.positions`.
    pub fluid: Option<u16>,
    /// `plc.positions.count`.
    pub plc: Option<u16>,
    /// `fluid.position_range`.
    pub range: Option<ew_schema::RangeU16>,
}

impl PartPositions {
    /// What `part` says.
    pub fn of(part: &ew_schema::Part) -> PartPositions {
        let s = &part.sections;
        PartPositions {
            fluid: s.fluid.as_ref().and_then(|f| f.positions),
            plc: s.plc.as_ref().and_then(|p| p.positions.as_ref()).map(|p| p.count),
            range: s.fluid.as_ref().and_then(|f| f.position_range.clone()),
        }
    }

    /// The count of positions a device placed from the part has: its `fluid.positions`, else its
    /// `plc.positions.count`; `None` for a part without either.
    pub fn count(&self) -> Option<u16> {
        self.fluid.or(self.plc)
    }
}

/// The count of positions of a device (doc 11 §3.2 rule 1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PositionCount {
    /// The part's count.
    pub part: u16,
    /// The range the part is made in: `None` for a part of one size, a range that leaves out the part's count (a
    /// file written by hand) and a module under a terminal (a sub-base has its part's count).
    pub range: Option<ew_schema::RangeU16>,
    /// The device's count: its `valve_terminal.positions` where the range holds it, else the part's.
    pub own: u16,
}

/// The count of positions of a device whose `i`-th part use's copy says `part(i)`, the one rule for the model and
/// a command's transaction (doc 11 §3.2 rule 1). The part's count is the `fluid.positions` of the first part use that
/// has it, else `plc.positions.count` of the part named by `plc_module.part_use`, else of the first part use that has
/// it; its range is that part use's `fluid.position_range`. `None` for a device without (no module).
pub fn position_count(dev: &Device, part: impl Fn(usize) -> PartPositions) -> Option<PositionCount> {
    let n = dev.parts.len();
    let (count, range) = match (0..n).find_map(|i| {
        let p = part(i);
        p.fluid.map(|c| (c, p.range))
    }) {
        Some(found) => found,
        None => {
            let of = |i: usize| {
                let p = part(i);
                p.plc.map(|c| (c, p.range))
            };
            match dev.aspects.plc_module.as_ref().and_then(|m| m.part_use) {
                Some(i) => of(usize::from(i))?,
                None => (0..n).find_map(of)?,
            }
        }
    };
    let sub_base = dev.parent.is_some() && dev.aspects.plc_station.is_none();
    let range = range.filter(|r| !sub_base && r.contains(count));
    let own = range
        .as_ref()
        .and_then(|r| {
            dev.aspects
                .valve_terminal
                .as_ref()
                .and_then(|v| v.positions)
                .filter(|c| r.contains(*c))
        })
        .unwrap_or(count);
    Some(PositionCount {
        part: count,
        range,
        own,
    })
}

/// A valve terminal gives on each position what its part's PLC section gives on each at the count that section is
/// written for (doc 11 §3.2 rule 6): its solenoid map's `positions.count`, which Parts shows and does not type, else the
/// part's count. The channels of every spec of `section`, its I/O widths and that count are scaled from it to the
/// device's count (its own in a range, else its part's Positions). Nothing for a device at that count, or a section
/// whose channels or widths do not divide evenly over it (Parts refuses such a range).
pub fn scale_to_count(section: &mut ew_schema::PlcSection, count: &PositionCount) {
    let from = written_for(section, count.part);
    let to = count.own;
    if from == to || from == 0 {
        return;
    }
    if !divides_over(section, from) {
        return;
    }
    for s in section
        .channels
        .iter_mut()
        .chain(section.more_channels.iter_mut())
    {
        s.count = (s.count / from).saturating_mul(to);
    }
    for r in &mut section.io {
        r.bits = (r.bits / u32::from(from)).saturating_mul(u32::from(to));
    }
    if let Some(p) = section.positions.as_mut() {
        p.count = to;
    }
}

/// The count of positions a part's PLC section is written for (doc 11 §3.2 rule 6): its solenoid map's
/// `positions.count`, else `part`, the part's own count.
fn written_for(section: &ew_schema::PlcSection, part: u16) -> u16 {
    section.positions.as_ref().map_or(part, |p| p.count)
}

/// Whether the channels and the I/O widths of `section` divide evenly over `count` positions.
pub fn divides_over(section: &ew_schema::PlcSection, count: u16) -> bool {
    count > 0
        && section
            .channels
            .iter()
            .chain(&section.more_channels)
            .all(|s| s.count % count == 0)
        && section.io.iter().all(|r| r.bits % u32::from(count) == 0)
}

/// Why Parts refuses the range of positions of `part` (doc 11 §3.2, "What Parts shows"), checked on Save with
/// Positions, Fewest and Most together, whatever order they were typed in: the field that says it
/// (`sections.fluid.positions`, `sections.fluid.position_range.min` or `.max`) and the sentence; `None` for a part
/// without a range, or with a range a terminal can be made in. Refused: a range whose fewest is above its most; a
/// range without the part's count (at Positions), or that leaves out Positions (at Positions, the count outside its
/// range); on a terminal with a bus node, outputs that do not divide evenly over the count its PLC section is written
/// for, or are not the solenoids of those positions alone; on a multipin terminal, a top position whose solenoid needs
/// a pin above the plug's last.
pub fn position_range_refusal(part: &ew_schema::Part) -> Option<(&'static str, ew_l10n::Text)> {
    const POSITIONS: &str = "sections.fluid.positions";
    const MIN: &str = "sections.fluid.position_range.min";
    const MAX: &str = "sections.fluid.position_range.max";
    let fluid = part.sections.fluid.as_ref()?;
    let range = fluid.position_range.as_ref()?;
    if range.min > range.max {
        let (a, b) = (range.min.to_string(), range.max.to_string());
        return Some((MIN, text!("part-range-order", a, b)));
    }
    let p = PartPositions::of(part);
    let Some(count) = p.count() else {
        return Some((POSITIONS, text!("part-range-no-count")));
    };
    if !range.contains(count) {
        let (a, b, c) = (range.min.to_string(), range.max.to_string(), count.to_string());
        let at = if p.fluid.is_some() { POSITIONS } else { MAX };
        return Some((at, text!("part-range-leaves-out", a, b, c)));
    }
    if let Some(plc) = &part.sections.plc {
        // The PLC data is written for its own count (`scale_to_count`).
        let count = written_for(plc, count);
        let outputs: u32 = plc
            .channels
            .iter()
            .chain(&plc.more_channels)
            .map(|s| u32::from(s.count))
            .sum();
        let (o, c) = (outputs.to_string(), count.to_string());
        if !divides_over(plc, count) {
            return Some((MAX, text!("part-range-not-divided", o, c)));
        }
        let per = plc.positions.as_ref().map_or(0, |m| m.map.len());
        if u32::try_from(per).ok().map(|n| n * u32::from(count)) != Some(outputs) {
            return Some((MAX, text!("part-range-not-solenoids", o, c)));
        }
    }
    // A multipin plug's last pin: the highest pin number of the part's pins.
    let last = part
        .cp_pattern
        .iter()
        .filter_map(|c| c.designation.as_str().parse::<u32>().ok())
        .max();
    if let Some(last) = last.filter(|_| !fluid.pins.is_empty()) {
        for e in &fluid.pins {
            let Some(pin) = crate::plc::eval_map(
                &e.pin,
                ew_plcaddr::MapVar::P,
                u32::from(range.max).saturating_sub(1),
            ) else {
                continue;
            };
            if pin > last {
                let words = (range.max.to_string(), e.solenoid.as_str().to_owned());
                return Some((
                    MAX,
                    text!(
                        "part-range-pin",
                        words.0,
                        words.1,
                        pin.to_string(),
                        last.to_string()
                    ),
                ));
            }
        }
    }
    None
}

/// Whether a child of a valve terminal stands in its row of modules, not in its row of valve positions: it carries the
/// `plc_module` aspect. The two rows are numbers that never meet (doc 10 §3.7): a module's `Device.position` counts the
/// terminal's modules alone, a valve's or a plate's its valve positions, and a reader of either row passes the other
/// by.
pub fn in_module_row(child: &Device) -> bool {
    child.aspects.plc_module.is_some()
}

/// `valve_slots(module)` (doc 11 §5.6): the occupancy of each position 1 … n of a module, n its
/// [`valve_positions`]: a [`ValveSlot::Valve`] (of two valve or plate children at a position, the lower ID holds it), a
/// [`ValveSlot::Blank`] or [`ValveSlot::Empty`]; a child that is neither a valve nor a plate leaves its position empty.
/// The second children at a position and the children outside 1 … n are listed apart (EW-FL-013); a child module
/// ([`in_module_row`]) is in neither. Empty for a device that is no module. Policy Memo.
#[derive(Debug)]
pub struct ValveSlots;

impl Query for ValveSlots {
    type Key = Id<Device>;
    type Value = ValveSlotsV;
    const FAMILY: &'static str = "valve_slots";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Device>) -> Arc<ValveSlotsV> {
        let Some(count) = valve_positions(q, *key) else {
            return Arc::new(ValveSlotsV::default());
        };
        let devices = q.devices();
        let functions = q.functions();
        let fndefs = q.fndefs();
        let is_valve = |d: Id<Device>| {
            q.idx().functions_of_device(d).any(|f| {
                functions
                    .get(f)
                    .and_then(|f| fndefs.get(f.def))
                    .is_some_and(|def| def.item.contact_kind == ContactKind::Valve)
            })
        };
        let mut children: Vec<Id<Device>> = q.idx().device_children(*key).collect();
        children.sort();
        let mut out = ValveSlotsV {
            count,
            slots: vec![ValveSlot::Empty; usize::from(count)],
            second: Vec::new(),
            outside: Vec::new(),
        };
        let mut held = vec![false; usize::from(count)];
        for c in children {
            let Some(d) = devices.get(c) else { continue };
            let Some(p) = d.position.filter(|_| !in_module_row(d)) else {
                continue;
            };
            let Some(i) = usize::try_from(p)
                .ok()
                .filter(|i| (1..=usize::from(count)).contains(i))
            else {
                out.outside.push((p, c));
                continue;
            };
            let slot = if d.kind == Some(DeviceKind::BlankingPlate) {
                ValveSlot::Blank { device: c }
            } else if is_valve(c) {
                ValveSlot::Valve {
                    device: c,
                    state: d.state.clone(),
                }
            } else {
                continue;
            };
            if held[i - 1] {
                out.second.push((p, c));
            } else {
                held[i - 1] = true;
                out.slots[i - 1] = slot;
            }
        }
        out.second.sort();
        out.outside.sort();
        Arc::new(out)
    }
}

/// `tracked_process_tag(valve)` (doc 11 §3.3): the process tag of the [`tracked_target`], else the
/// valve's own; `None` when neither has one.
pub fn tracked_process_tag(q: &Q, valve: Id<Device>) -> Option<String> {
    let devices = q.devices();
    let tag = |d: Id<Device>| {
        devices
            .get(d)
            .and_then(|d| d.process_tag.as_ref())
            .map(|t| t.as_str().to_owned())
    };
    tracked_target(q, valve).and_then(tag).or_else(|| tag(valve))
}

/// One physical tube (doc 11 §5.1, FR-FLU-031): a fluid connection, or the connections joined through pairs of fluid
/// interruption points; every drawn fluid junction is a tee, so each of its branches is its own tube.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FluidTube {
    /// The tube ID: the connection at a target-side interruption point, else the lowest connection ID.
    pub id: Id<Connection>,
    /// The connections it is made of, in ID order.
    pub constituents: Vec<Id<Connection>>,
    /// Its two ends: CPs or junctions (tees), never a paired interruption point.
    pub ends: [EndpointKey; 2],
}

/// `fluid_tubes()` (doc 11 §5.1): the physical tubes of the project, in ID order. A fluid interruption point joins
/// the connection at it with the connection at its one partner when it is that partner's only one too
/// ([`crate::IpPairing::pair_of`]) and each has exactly one fluid connection; any other interruption point, a source
/// with several targets and each of those targets included, is a tube end. A line that is a fitting mounted in its
/// port ([`port_mounted`]) is no tube. Policy Memo.
#[derive(Debug)]
pub struct FluidTubes;

impl Query for FluidTubes {
    type Key = ();
    type Value = Vec<FluidTube>;
    const FAMILY: &'static str = "fluid_tubes";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<FluidTube>> {
        let mut lines: BTreeMap<Id<Connection>, (EndpointKey, EndpointKey)> = BTreeMap::new();
        let mut at: BTreeMap<EndpointKey, Vec<Id<Connection>>> = BTreeMap::new();
        for (id, c) in q.connections().iter() {
            if !matches!(c.kind, ConnectionKind::Fluid(_)) || port_mounted(q, c).is_some() {
                continue;
            }
            let Some((a, b)) = ends(c) else { continue };
            lines.insert(id, (a, b));
            at.entry(a).or_default().push(id);
            at.entry(b).or_default().push(id);
        }
        let pairing = q.get::<IpPairingQ>(());
        // The single line at a fluid interruption point, when it has exactly one.
        let single = |f: Id<Function>| -> Option<(EndpointKey, Id<Connection>)> {
            let cp = fluid_ip_cp(q, f)?;
            let key = EndpointKey::Cp(cp.function, cp.idx);
            match at.get(&key).map(Vec::as_slice) {
                Some([one]) => Some((key, *one)),
                _ => None,
            }
        };
        let mut dsu: Dsu<Id<Connection>> = Dsu::default();
        let mut joined: BTreeSet<EndpointKey> = BTreeSet::new();
        let mut target_side: BTreeSet<Id<Connection>> = BTreeSet::new();
        for id in lines.keys() {
            dsu.node(*id);
        }
        for f in pairing.ips.keys() {
            let Some((key, line)) = single(*f) else { continue };
            let Some(p) = pairing.pair_of(*f) else { continue };
            let Some((pkey, pline)) = single(p) else { continue };
            let (a, b) = (dsu.node(line), dsu.node(pline));
            dsu.union(a, b);
            joined.insert(key);
            joined.insert(pkey);
            let target = q.functions().get(*f).is_some_and(
                |x| matches!(&x.kind, FunctionKind::Ip(ip) if ip.direction == IpDirection::Target),
            );
            if target {
                target_side.insert(line);
            }
        }
        let mut out: Vec<FluidTube> = dsu
            .groups()
            .into_iter()
            .filter_map(|mut constituents| {
                constituents.sort();
                let mut free: Vec<EndpointKey> = constituents
                    .iter()
                    .filter_map(|c| lines.get(c))
                    .flat_map(|(a, b)| [*a, *b])
                    .filter(|e| !joined.contains(e))
                    .collect();
                if free.len() != 2 {
                    // A cycle through interruption points: the first line's ends.
                    let (a, b) = lines.get(constituents.first()?)?;
                    free = vec![*a, *b];
                }
                let id = constituents
                    .iter()
                    .find(|c| target_side.contains(c))
                    .copied()
                    .unwrap_or(constituents[0]);
                Some(FluidTube {
                    id,
                    constituents,
                    ends: [free[0], free[1]],
                })
            })
            .collect();
        out.sort_by_key(|t| t.id);
        Arc::new(out)
    }
}

/// The physical tube fluid line `line` is part of ([`FluidTubes`]); `None` for a line that is part of none.
pub fn tube_of(q: &Q, line: Id<Connection>) -> Option<FluidTube> {
    let c = q.connections().get(line)?;
    if !matches!(c.kind, ConnectionKind::Fluid(_)) || port_mounted(q, c).is_some() {
        return None;
    }
    let (a, b) = ends(c)?;
    let at_ip = |e: EndpointKey| matches!(e, EndpointKey::Cp(f, _) if fluid_ip_cp(q, f).is_some());
    if at_ip(a) || at_ip(b) {
        let tubes = q.get::<FluidTubes>(());
        return tubes.iter().find(|t| t.constituents.contains(&line)).cloned();
    }
    Some(FluidTube {
        id: line,
        constituents: vec![line],
        ends: [a, b],
    })
}

/// What a person set on a tube (doc 11 §2.4 rule 9): the values the tube list, Properties, the checks and every sum read.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SetOnTube {
    /// The length typed for the whole tube.
    pub length: Option<Nm>,
    /// Its tube values ([`own_tube_spec`]).
    pub tube: TubeSpec,
}

/// What is set on the tube fluid line `line` is part of, whichever of its lines holds it; on the line alone where it is
/// part of no tube (a fitting in its port).
pub fn set_on_tube(q: &Q, line: Id<Connection>) -> SetOnTube {
    let (own, lines) = tube_of(q, line).map_or((line, vec![line]), |t| (t.id, t.constituents));
    SetOnTube {
        length: typed_sum(q, &lines).filter(|n| n.0 > 0),
        tube: own_tube_spec(q, own, &lines),
    }
}

/// The typed length of the fluid lines `lines` of one tube (doc 11 §2.4 rule 5): the sum of their typed lengths where
/// each of them has one, else `None`. A line whose tube is counted on another of its lines has a typed length of 0 mm,
/// so a sum of 0 says that these lines hold no length of their own.
pub fn typed_sum(q: &Q, lines: &[Id<Connection>]) -> Option<Nm> {
    lines
        .iter()
        .try_fold(Nm(0), |sum, l| match &q.connections().get(*l)?.kind {
            ConnectionKind::Fluid(line) => match line.length {
                LengthSource::Manual(n) => sum.0.checked_add(n.0).map(Nm),
                _ => None,
            },
            _ => None,
        })
}

/// The tube set on the fluid lines `lines` of one tube, whose own line ([`FluidTube::id`]) is `own`: what the own line
/// sets, else what the first other line that sets one does; empty where none does. One line's values are taken whole:
/// a size of one line is never put with the part of another.
fn own_tube_spec(q: &Q, own: Id<Connection>, lines: &[Id<Connection>]) -> TubeSpec {
    std::iter::once(&own)
        .chain(lines.iter().filter(|l| **l != own))
        .filter_map(|l| match &q.connections().get(*l)?.kind {
            ConnectionKind::Fluid(line) => Some(&line.tube),
            _ => None,
        })
        .find(|t| !t.is_empty())
        .cloned()
        .unwrap_or_default()
}
