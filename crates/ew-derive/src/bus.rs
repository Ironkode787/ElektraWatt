// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bus model's derived data (doc 10 §2.7, §2.10, §3.8): the segments of a physical net
//! (`bus_segments(pnet)`, algorithm A5), the members of a logical net (`net_members(lnet)`), the texts of a bus port
//! (its station address and termination, FR-BUS-004, FR-BUS-006) and the member count of a potential that a bus
//! segment carries (folio 909).
//!
//! **A5 as built.** The graph's nodes are the functions and junctions at the ends of `Bus` connections, and every
//! port function of the net. A function is one node: a connector's In, Out and device-side entries are its CPs, so
//! its through-link is the node itself, and the plug-on link is the page-less `Bus` connection between the
//! connector and the port (doc 10 §2.7). The edges are the `Bus` connections; a connection's cable
//! (`BusLine.cable`) is a member of the segment between the two nodes it joins. Two nodes joined by several
//! connections (A and B drawn as two lines) are one edge. A component belongs to every physical net that one of its
//! port functions names. Its ends are its functions with at most one neighbour, and every external interruption
//! point (an IP with an `ExternalRef`). The walk starts at the master end (the end that is the logical net's
//! master, a port or an external interruption point), else at the end with the smallest (`order_hint` position,
//! ID); it visits neighbours in that order, so a branched component (a stub, which EW-BUS-006 reports on PROFIBUS DP
//! above 1.5 Mbit/s) still has one deterministic member order. Junctions carry the line but are not members.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    AddrValue, BusPort, BusSystem, Connection, ConnectionKind, Device, Endpoint, ExternalRef, Function,
    FunctionKind, Junction, LogicalNet, NetAddress, OnOff, PhysicalNet, PortRole,
};

use crate::Q;
use crate::nets::CpRef;
use crate::potentials::Potential;
use crate::query::{Policy, Query};

/// A bus system's name as the lists and the window print it (a proper name, the same in every language).
pub fn bus_word(b: &BusSystem) -> &'static str {
    match b {
        BusSystem::ProfibusDp => "PROFIBUS DP",
        BusSystem::Profinet => "PROFINET",
        BusSystem::EtherCat => "EtherCAT",
        BusSystem::EthernetIp => "EtherNet/IP",
        BusSystem::IoLink => "IO-Link",
        BusSystem::Asi => "AS-i",
        BusSystem::CanOpen => "CANopen",
        BusSystem::ModbusTcp => "Modbus TCP",
        BusSystem::Unknown(_) => "other",
    }
}

/// A member of a bus segment, in walk order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SegmentMember {
    /// A function on the line: a bus port, a connector's port, or an external interruption point at an end.
    Function(Id<Function>),
    /// The cable of the `Bus` connections between the members before and after it (`BusLine.cable`).
    Cable(Id<Device>),
}

/// One segment of a physical net (doc 10 §3.8 A5).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct BusSegment {
    /// The members in walk order from the start end: functions and the cables between them.
    pub members: Vec<SegmentMember>,
    /// The ends: the start end first, then the others in (`order_hint` position, ID) order. Empty for a ring.
    pub ends: Vec<Id<Function>>,
    /// The ends that are external interruption points (the partner's side is outside the project).
    pub external_ends: Vec<Id<Function>>,
    /// The logical net of the segment's ports (the smallest ID when they name several; `None` when none does).
    pub logical_net: Option<Id<LogicalNet>>,
    /// Whether a node has more than two neighbours: a line bus with a branch (EW-BUS-006's stub).
    pub branched: bool,
}

impl BusSegment {
    /// The functions of the segment in walk order.
    pub fn functions(&self) -> impl Iterator<Item = Id<Function>> + '_ {
        self.members.iter().filter_map(|m| match m {
            SegmentMember::Function(f) => Some(*f),
            SegmentMember::Cable(_) => None,
        })
    }
}

/// A node of the A5 graph.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Node {
    Function(Id<Function>),
    Junction(Id<Junction>),
}

fn node(e: &Endpoint) -> Option<Node> {
    match e {
        Endpoint::Cp(f, _) => Some(Node::Function(*f)),
        Endpoint::Junction(j) => Some(Node::Junction(*j)),
        Endpoint::Unknown(_) => None,
    }
}

/// The bus graph of the snapshot: per node, its neighbours with the cables of the edge between them.
type Graph = BTreeMap<Node, BTreeMap<Node, BTreeSet<Id<Device>>>>;

/// The graph of the bus lines as they are drawn, or, `built`, of those that are laid ([`crate::bus_line_laid`]).
fn bus_graph(q: &Q, built: bool) -> Graph {
    let mut graph: Graph = BTreeMap::new();
    for (_, c) in q.connections().iter() {
        let ConnectionKind::Bus(line) = &c.kind else {
            continue;
        };
        let (Some(a), Some(b)) = (node(&c.a), node(&c.b)) else {
            continue;
        };
        if a == b || (built && !crate::bom::bus_line_laid(q, c)) {
            continue;
        }
        for (x, y) in [(a, b), (b, a)] {
            let cables = graph.entry(x).or_default().entry(y).or_default();
            if let Some(cable) = line.cable {
                cables.insert(cable);
            }
        }
    }
    graph
}

/// Whether a function is an external interruption point (an IP whose `ExternalRef` names the other side).
fn is_external_ip(f: &Function) -> bool {
    matches!(&f.kind, FunctionKind::Ip(ip) if ip.external.is_some())
}

/// `bus_segments(pnet)`: the segments of a physical net, algorithm A5 of doc 10 §3.8 (see the module doc), in the
/// order of their start ends. Empty for a net that no port names.
#[derive(Debug)]
pub struct BusSegments;

impl Query for BusSegments {
    type Key = Id<PhysicalNet>;
    type Value = Vec<BusSegment>;
    const FAMILY: &'static str = "bus_segments";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<BusSegment>> {
        Arc::new(Self::walk(q, *key, false))
    }
}

/// [`BusSegments`] as the cabinet is built, which Check project reads: over the lines that are laid alone
/// ([`crate::bus_line_laid`]). A port that the others cut off from every other is on no bus, so in no segment.
pub fn built_bus_segments(q: &Q, pnet: Id<PhysicalNet>) -> Vec<BusSegment> {
    BusSegments::walk(q, pnet, true)
}

impl BusSegments {
    fn walk(q: &Q, pnet: Id<PhysicalNet>, built: bool) -> Vec<BusSegment> {
        let functions = q.functions();
        let Some(net) = q.table::<PhysicalNet>().get(pnet) else {
            return Vec::new();
        };
        let port = |f: Id<Function>| functions.get(f).and_then(|f| f.bus_port.clone());
        let of_net = |f: Id<Function>| port(f).is_some_and(|p| p.physical_net == Some(pnet));
        let mut graph = bus_graph(q, built);
        // the ports of the net are nodes even without a connection; as built, not one whose drawn lines are all out
        let drawn = built.then(|| bus_graph(q, false));
        for (id, _) in functions.iter() {
            let node = Node::Function(id);
            if of_net(id) && !(drawn.as_ref()).is_some_and(|d| d.contains_key(&node)) {
                graph.entry(node).or_default();
            }
        }
        let hint: BTreeMap<Id<Function>, usize> = net
            .order_hint
            .iter()
            .enumerate()
            .rev()
            .map(|(i, f)| (*f, i))
            .collect();
        let rank = |n: &Node| match n {
            Node::Function(f) => (hint.get(f).copied().unwrap_or(usize::MAX), 0u8, f.as_uuid()),
            Node::Junction(j) => (usize::MAX, 1u8, j.as_uuid()),
        };
        let mut seen: BTreeSet<Node> = BTreeSet::new();
        let mut out: Vec<(Node, BusSegment)> = Vec::new();
        let starts: Vec<Node> = graph.keys().copied().collect();
        for first in starts {
            if seen.contains(&first) {
                continue;
            }
            // the component of `first`
            let mut component: BTreeSet<Node> = BTreeSet::new();
            let mut stack = vec![first];
            while let Some(n) = stack.pop() {
                if component.insert(n) {
                    stack.extend(graph.get(&n).into_iter().flat_map(|m| m.keys().copied()));
                }
            }
            seen.extend(component.iter().copied());
            let fns: Vec<Id<Function>> = component
                .iter()
                .filter_map(|n| match n {
                    Node::Function(f) => Some(*f),
                    Node::Junction(_) => None,
                })
                .collect();
            if !fns.iter().any(|f| of_net(*f)) {
                continue;
            }
            let degree = |n: &Node| graph.get(n).map_or(0, BTreeMap::len);
            let external_of = |f: Id<Function>| functions.get(f).is_some_and(|f| is_external_ip(f));
            let mut ends: Vec<Id<Function>> = fns
                .iter()
                .copied()
                .filter(|f| degree(&Node::Function(*f)) <= 1 || external_of(*f))
                .collect();
            ends.sort_by_key(|f| rank(&Node::Function(*f)));
            let logical_net = fns
                .iter()
                .filter_map(|f| port(*f).and_then(|p| p.logical_net))
                .min();
            let master = logical_net
                .and_then(|n| q.table::<LogicalNet>().get(n))
                .and_then(|n| match &n.master {
                    Some(Endpoint::Cp(f, _)) => Some(*f),
                    _ => None,
                });
            if let Some(m) = master.filter(|m| ends.contains(m)) {
                ends.retain(|e| *e != m);
                ends.insert(0, m);
            }
            let start = ends.first().map(|f| Node::Function(*f)).or_else(|| {
                component
                    .iter()
                    .copied()
                    .filter(|n| matches!(n, Node::Function(_)))
                    .min_by_key(|n| rank(n))
            });
            let Some(start) = start else { continue };
            // depth-first walk from the start, neighbours by rank; a cable at its first edge
            let mut members = Vec::new();
            let mut cables_seen: BTreeSet<Id<Device>> = BTreeSet::new();
            let mut visited: BTreeSet<Node> = BTreeSet::new();
            let mut stack: Vec<(Node, Option<Node>)> = vec![(start, None)];
            while let Some((n, from)) = stack.pop() {
                if !visited.insert(n) {
                    continue;
                }
                if let Some(from) = from {
                    for cable in graph.get(&from).and_then(|m| m.get(&n)).into_iter().flatten() {
                        if cables_seen.insert(*cable) {
                            members.push(SegmentMember::Cable(*cable));
                        }
                    }
                }
                if let Node::Function(f) = n {
                    members.push(SegmentMember::Function(f));
                }
                let mut next: Vec<Node> = graph
                    .get(&n)
                    .into_iter()
                    .flat_map(|m| m.keys().copied())
                    .filter(|m| !visited.contains(m))
                    .collect();
                next.sort_by_key(|m| rank(m));
                for m in next.into_iter().rev() {
                    stack.push((m, Some(n)));
                }
            }
            let external_ends = ends.iter().copied().filter(|f| external_of(*f)).collect();
            let branched = component.iter().any(|n| degree(n) > 2);
            out.push((
                start,
                BusSegment {
                    members,
                    ends,
                    external_ends,
                    logical_net,
                    branched,
                },
            ));
        }
        out.sort_by_key(|(start, _)| rank(start));
        out.into_iter().map(|(_, s)| s).collect()
    }
}

/// The master of a logical net (FR-BUS-005).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NetMaster {
    /// A bus port of this project.
    Port(Id<Function>),
    /// An external interruption point: the partner is outside the project, named by the IP's `ExternalRef` (
    /// §11.1: JE-N1000-03 in +J-E-206). It is no device here, so it is in no BOM.
    External {
        /// The interruption point.
        ip: Id<Function>,
        /// Its external reference.
        external: Id<ExternalRef>,
    },
    /// An endpoint that names no function of the project (a junction, a removed function, a newer form).
    Other,
}

/// The members of a logical net: its ports in ID order, the passive ports it runs through, and its master.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct NetMembers {
    /// The functions whose bus port names the net, in ID order.
    pub ports: Vec<Id<Function>>,
    /// The passive ports of the net's bus that `Bus` lines join to its ports, directly or through other passive ports
    /// (an unmanaged switch, a bus plug: they pass the net through and name none, doc 10 §2.7), in ID order.
    pub through: Vec<Id<Function>>,
    /// The master; `None` when the net names none.
    pub master: Option<NetMaster>,
}

/// `net_members(lnet)`: the ports of a logical net and its master (doc 10 §2.10).
#[derive(Debug)]
pub struct NetMembersOf;

impl Query for NetMembersOf {
    type Key = Id<LogicalNet>;
    type Value = NetMembers;
    const FAMILY: &'static str = "net_members";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<NetMembers> {
        let Some(net) = q.table::<LogicalNet>().get(*key) else {
            return Arc::new(NetMembers::default());
        };
        let functions = q.functions();
        let ports: Vec<Id<Function>> = functions
            .iter()
            .filter(|(_, f)| f.bus_port.as_ref().is_some_and(|p| p.logical_net == Some(*key)))
            .map(|(id, _)| id)
            .collect();
        let through = passed_through(q, &ports, &net.bus);
        let master = net.master.as_ref().map(|m| match m {
            Endpoint::Cp(f, _) => match functions.get(*f) {
                Some(func) => match &func.kind {
                    FunctionKind::Ip(ip) => {
                        ip.external
                            .map_or(NetMaster::Other, |external| NetMaster::External {
                                ip: *f,
                                external,
                            })
                    }
                    _ if func.bus_port.is_some() => NetMaster::Port(*f),
                    _ => NetMaster::Other,
                },
                None => NetMaster::Other,
            },
            _ => NetMaster::Other,
        });
        Arc::new(NetMembers {
            ports,
            through,
            master,
        })
    }
}

/// The passive ports of bus `bus` that `Bus` lines reach from `ports`, walking on through passive ports only (the walk
/// of normaliser N6, which gives such a port no net), in ID order.
fn passed_through(q: &Q, ports: &[Id<Function>], bus: &BusSystem) -> Vec<Id<Function>> {
    let functions = q.functions();
    let lines: Vec<[Option<Id<Function>>; 2]> = q
        .connections()
        .iter()
        .filter(|(_, c)| matches!(c.kind, ConnectionKind::Bus(_)))
        .map(|(_, c)| [c.a.function(), c.b.function()])
        .collect();
    let passive = |f: Id<Function>| {
        functions
            .get(f)
            .and_then(|x| x.bus_port.as_ref())
            .is_some_and(|p| p.role == PortRole::Passive && p.bus == *bus)
    };
    let mut seen: BTreeSet<Id<Function>> = BTreeSet::new();
    let mut queue: Vec<Id<Function>> = ports.to_vec();
    while let Some(f) = queue.pop() {
        for [a, b] in &lines {
            let other = match (a, b) {
                (Some(a), b) if *a == f => *b,
                (a, Some(b)) if *b == f => *a,
                _ => None,
            };
            if let Some(o) = other.filter(|o| passive(*o)) {
                if seen.insert(o) {
                    queue.push(o);
                }
            }
        }
    }
    seen.into_iter().collect()
}

/// A bus line's end as the bus lists name it: an interruption point with an external partner by that partner
/// (`external_partner_text`), a port by its device's tag and interface (`-201U1:DP`), a passive port (a connector) by
/// its device's tag alone, a port without a device by its interface, another interruption point by its name. The device
/// is written by `name`.
pub fn bus_end_label(q: &Q, f: Id<Function>, name: &crate::Naming) -> String {
    let Some(func) = q.functions().get(f) else {
        return String::new();
    };
    let tag = |d: Id<Device>| name(d, None);
    match (&func.bus_port, func.device, &func.kind) {
        (_, _, FunctionKind::Ip(ip)) if ip.external.is_some() => ip
            .external
            .map(|e| external_partner_text(q, e))
            .unwrap_or_default(),
        (Some(p), Some(d), _) if p.role == PortRole::Passive => tag(d),
        (Some(p), Some(d), _) => format!("{}:{}", tag(d), p.interface),
        (Some(p), None, _) => p.interface.to_string(),
        (None, _, FunctionKind::Ip(ip)) => ip.name.to_string(),
        (None, _, _) => String::new(),
    }
}

/// The ends of one core of a bus cable, over which no wire runs (the bus line uses every core of its cable): at
/// each end of the cable's line the pin its port's signal map gives the core ([`bus_core_pins`]), else the end itself
/// ([`bus_end_label`]), its device written by `name`; `None` at both for a cable that carries no line.
pub fn bus_core_ends(
    q: &Q,
    cable: Id<Device>,
    core: &str,
    shield: bool,
    name: &crate::Naming,
) -> [Option<String>; 2] {
    let Some(line) = cable_bus_line(q, cable) else {
        return [None, None];
    };
    let pins = bus_core_pins(q, cable, core, shield);
    let end = |i: usize, e: &Endpoint| match (pins[i], e.function()) {
        (Some(cp), _) => Some(crate::cp_label_with(q, cp, name)),
        (None, Some(f)) => Some(bus_end_label(q, f, name)),
        (None, None) => None,
    };
    [end(0, &line.a), end(1, &line.b)]
}

/// The `Bus` line a cable carries: the one of the lowest ID; `None` for a cable that carries none.
pub fn cable_bus_line(q: &Q, cable: Id<Device>) -> Option<Connection> {
    q.connections()
        .iter()
        .filter(|(_, c)| matches!(&c.kind, ConnectionKind::Bus(l) if l.cable == Some(cable)))
        .min_by_key(|(id, _)| *id)
        .map(|(_, c)| (**c).clone())
}

/// The pins of one core of a bus cable at the two ends of the cable's `Bus` line (FR-BUS-023, doc 08 §7.5): at each
/// end whose function is a bus port, the pin that the port part's signal map (`PartBusPort.signals`) gives the core's
/// signal (the core's name, compared without regard to ASCII case; `SHIELD` for a shield core), found as a CP with
/// that designation on a function of the port's device that a multi-line page draws: the port's multi-line
/// representation. `None` at an end without a port, a signal map entry or such a pin. The line is the cable's `Bus`
/// connection of the lowest ID; its end `a` is the first entry.
pub fn bus_core_pins(q: &Q, cable: Id<Device>, core: &str, shield: bool) -> [Option<CpRef>; 2] {
    let Some(line) = cable_bus_line(q, cable) else {
        return [None, None];
    };
    let signal = if shield { "SHIELD" } else { core };
    let pin = |e: &Endpoint| match e {
        Endpoint::Cp(f, _) => port_pin(q, *f, signal),
        _ => None,
    };
    [pin(&line.a), pin(&line.b)]
}

/// The CP of the multi-line representation of the bus port `function` that its part's signal map gives `signal`.
fn port_pin(q: &Q, function: Id<Function>, signal: &str) -> Option<CpRef> {
    let functions = q.functions();
    let func = functions.get(function)?;
    let port = func.bus_port.as_ref()?;
    let device = func.device?;
    let parts = q.parts();
    let pin = q.devices().get(device)?.parts.iter().find_map(|u| {
        let copy = parts.get(u.part.copy)?;
        let part_port = copy
            .item
            .sections
            .bus
            .as_ref()?
            .ports
            .iter()
            .find(|p| p.interface == port.interface && p.port_label == port.port_label)?;
        part_port
            .signals
            .iter()
            .find(|(s, _)| s.as_str().eq_ignore_ascii_case(signal))
            .map(|(_, pin)| pin.as_str().to_owned())
    })?;
    let multi_line = |f: Id<Function>| {
        q.idx().reps_of_function(f).any(|r| {
            q.reps()
                .get(r)
                .and_then(|r| q.pages().get(r.page))
                .is_some_and(|p| p.kind == ew_schema::PageType::MultiLine)
        })
    };
    let mut candidates: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    candidates.sort();
    candidates.into_iter().filter(|f| multi_line(*f)).find_map(|f| {
        q.get::<crate::FunctionCps>(f)
            .iter()
            .find(|cp| cp.designation == pin)
            .map(|cp| CpRef::new(f, cp.idx))
    })
}

/// The station address as a drawing prints it (FR-BUS-006), a text by key in the page's language: "Node TBD" for the
/// open item, "Node " and the address of [`net_address_text`] otherwise ("Node 3", "Node cpx-1 192.168.0.10"); `None`
/// for a port without an address and for an address form of a newer format.
pub fn bus_address_text(port: &BusPort) -> Option<ew_l10n::Text> {
    match &port.address {
        AddrValue::Tbd => Some(text!("bus-node-tbd")),
        AddrValue::Value(a) => net_address_text(a).map(|t| text!("bus-node", t)),
        AddrValue::NotApplicable | AddrValue::Unknown(_) => None,
    }
}

/// The bus address of a PLC station as the I/O list and the channel view print it (doc 10 §5): the address of the
/// first bus port (by function ID) of the station device that has one: `Tbd` for the open item, else a value that
/// [`net_address_text`] prints. `None` when no port has such an address.
pub fn station_bus_address(q: &Q, station: Id<Device>) -> Option<AddrValue> {
    let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(station).collect();
    functions.sort();
    let table = q.functions();
    functions.into_iter().find_map(|f| {
        let address = table.get(f)?.bus_port.as_ref()?.address.clone();
        match &address {
            AddrValue::Tbd => Some(address),
            AddrValue::Value(a) => net_address_text(a).map(|_| address),
            AddrValue::NotApplicable | AddrValue::Unknown(_) => None,
        }
    })
}

/// A bus address as reports print it: a PROFIBUS address as its number ("3"); a PROFINET address as its device name
/// and, when set, its IPv4 address ("cpx-1 192.168.0.10"); an EtherCAT address as its position and alias ("pos 2",
/// "alias 1001", "pos 2 alias 1001"); an IO-Link port as "port 3". `None` for an EtherCAT address without either and
/// for a form of a newer format.
pub fn net_address_text(address: &NetAddress) -> Option<String> {
    match address {
        NetAddress::Profibus(n) => Some(n.to_string()),
        NetAddress::Profinet(p) => Some(match p.ip {
            Some(ip) => format!("{} {ip}", p.name),
            None => p.name.to_string(),
        }),
        NetAddress::EtherCat(e) => match (e.position, e.alias) {
            (Some(p), Some(a)) => Some(format!("pos {p} alias {a}")),
            (Some(p), None) => Some(format!("pos {p}")),
            (None, Some(a)) => Some(format!("alias {a}")),
            (None, None) => None,
        },
        NetAddress::IoLinkPort(n) => Some(format!("port {n}")),
        NetAddress::Unknown(_) => None,
    }
}

/// The termination as a drawing prints it (FR-BUS-004: a property arrangement over `termination`): `Switch to "ON"`
/// or `Switch to "OFF"` for a port's termination ([`port_termination`]); `None` for none or a state of a newer format.
pub fn bus_termination_text(termination: Option<&OnOff>) -> Option<String> {
    match termination? {
        OnOff::On => Some("Switch to \"ON\"".to_owned()),
        OnOff::Off => Some("Switch to \"OFF\"".to_owned()),
        OnOff::Unknown(_) => None,
    }
}

/// The termination of port `f` as the project is drawn: its own switch, else that of the plug at a bus line's end on it
/// (doc 10 §2.7). The Bus navigator's badge and the port's page text read it.
pub fn port_termination(q: &Q, f: Id<Function>) -> Option<OnOff> {
    termination(q, f, false)
}

/// [`port_termination`] as the cabinet is built, which EW-BUS-004, the bus overview and the settings of the rework list
/// read: a device that is not fitted, and the plugs of a line that is not laid ([`crate::bus_line_laid`]), have no switch
/// to set.
pub fn built_termination(q: &Q, f: Id<Function>) -> Option<OnOff> {
    termination(q, f, true)
}

fn termination(q: &Q, f: Id<Function>, built: bool) -> Option<OnOff> {
    let func = q.functions().get(f)?;
    let fitted = !built || func.device.is_none_or(|d| crate::is_fitted(q, d));
    func.bus_port
        .as_ref()
        .filter(|_| fitted)
        .and_then(|p| p.termination.clone())
        .or_else(|| plug_termination(q, f, built))
}

/// The termination of a plug with a switch at a bus line's end on port `f` (doc 10 §2.7), the first by CP and line:
/// the terminating element of a port that has no switch of its own.
fn plug_termination(q: &Q, f: Id<Function>, built: bool) -> Option<OnOff> {
    q.idx()
        .connected_cps_of_function(f)
        .into_iter()
        .find_map(|(idx, mut conns)| {
            conns.sort();
            conns.into_iter().find_map(|c| {
                let conn = q.connections().get(c)?;
                let ConnectionKind::Bus(line) = &conn.kind else {
                    return None;
                };
                if built && !crate::bom::bus_line_laid(q, conn) {
                    return None;
                }
                [(&conn.a, &line.plug_a), (&conn.b, &line.plug_b)]
                    .into_iter()
                    .find_map(|(end, plug)| match (end, plug) {
                        (Endpoint::Cp(ef, ei), Some(p)) if (*ef, *ei) == (f, idx) => p.termination.clone(),
                        _ => None,
                    })
            })
        })
}

/// The members of a potential as folio 909 counts them: the connection points of devices, a terminal as
/// one member whatever its clamps and sides, and the external interruption points; the interruption points between
/// pages are not members. A potential that a bus segment carries counts the segment's members instead of their
/// CPs (D11: the DP potential reads segments): every function and cable of each segment one of whose functions has
/// a CP on the potential, so the cable between the external end and the connector is a member.
pub fn potential_member_count(q: &Q, p: &Potential) -> usize {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Member {
        Cp(ew_ids::Uuid, u16),
        Record(ew_ids::Uuid),
    }
    let on: BTreeSet<Id<Function>> = p.cps.iter().map(|c| c.function).collect();
    let mut segment_functions: BTreeSet<Id<Function>> = BTreeSet::new();
    let mut members: BTreeSet<Member> = BTreeSet::new();
    let physical: Vec<Id<PhysicalNet>> = q.table::<PhysicalNet>().ids().collect();
    for pnet in physical {
        for segment in q.get::<BusSegments>(pnet).iter() {
            if !segment.functions().any(|f| on.contains(&f)) {
                continue;
            }
            for m in &segment.members {
                match m {
                    SegmentMember::Function(f) => {
                        segment_functions.insert(*f);
                        members.insert(Member::Record(f.as_uuid()));
                    }
                    SegmentMember::Cable(c) => {
                        members.insert(Member::Record(c.as_uuid()));
                    }
                }
            }
        }
    }
    for cp in &p.cps {
        if segment_functions.contains(&cp.function) {
            continue;
        }
        let Some(f) = q.functions().get(cp.function) else {
            continue;
        };
        match (&f.kind, f.device) {
            (FunctionKind::Ip(ip), _) => {
                if ip.external.is_some() {
                    members.insert(Member::Cp(cp.function.as_uuid(), cp.idx));
                }
            }
            (_, Some(d)) if q.devices().get(d).is_some_and(|d| d.aspects.terminal.is_some()) => {
                members.insert(Member::Record(d.as_uuid()));
            }
            _ => {
                members.insert(Member::Cp(cp.function.as_uuid(), cp.idx));
            }
        }
    }
    members.len()
}

/// The printed name of a partner outside the project, "+J-E-206 / JE-N1000-03" (FR-XRF-012): how the network list
/// and the bus checks name an external master or segment end (FR-BUS-005).
pub fn external_partner_text(q: &Q, external: Id<ExternalRef>) -> String {
    crate::xref::external_text(q, external)
}
