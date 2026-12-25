// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Air consumption and force (doc 11 §5.7): `air_rows()`, the one query that the Actuator table and list, the Air
//! consumption tab and report, the Medium table's Consumption, an actuator's Duty group and EW-FL-018 to -020 read.
//!
//! - **The pressure of a port** comes from the keys of its net rooted in a pneumatic medium that carry one
//!   ([`MediumKey::pressure`], above 0): with several, the air is counted at the highest and the force at the lowest
//!   (rule 2). The first working port gives the advancing stroke's, the second the retracting stroke's
//!   ([`crate::actuator_working_ports`]: A and B, whatever a part prints at them).
//! - **The sizes** are the `fluid.cylinder` of the actuator's own part; an absent `acting` follows its piece: two
//!   working ports double-acting, one single-acting (rule 3).
//! - **The working tubes of a port** are the tubes of the nets [`crate::fluid_reach`] reaches from it, a passive in-line
//!   component crossed and a directional valve ending them; a tube that several actuators' ports reach counts once, in
//!   equal shares (rule 7).
//! - **A supply** is a pneumatic medium, its consumers the actuators whose first working port (else the second) it reaches; **its units**
//!   are the air-preparation devices whose outlet lies in its zone, each passing the air of the consumers its outlet
//!   reaches along the paths of the valve models (rules 9 and 10).
//!
//! The figures are integers, as everywhere in this crate: forces in millinewtons, free air in nanolitres at p_atm,
//! flows in nanolitres a minute, π to twelve decimals (its error never reaches a printed digit). Each is rounded once,
//! where it is printed ([`litres`], [`newtons`], [`percent`]; rule 15), so a sum is the sum of the values before rounding.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::natural_key;
use ew_model::EndpointKey;
use ew_schema::{CylinderActing, Device, Discipline, FluidPortRole, Function, Medium, Part};
use ew_units::{Dec3, Nm};

use crate::fluid_media::{MediumZones, node_net, paths_from};
use crate::nets::NetId;
use crate::query::{Policy, Query};
use crate::{FluidNets, FunctionCps, MediumRows, Q, TubeLength, TubeRows, short_tag};

/// π × 10¹².
const PI_E12: i128 = 3_141_592_653_590;
/// 10¹⁸: an area in µm² × 10¹² times a length in µm is a volume in nanolitres × 10¹⁸.
const E18: i128 = 1_000_000_000_000_000_000;

/// The atmosphere's pressure, 1.013 bar: free air is air at this pressure (rule 6). A constant of the program, not a
/// setting; the report's notes print it.
pub const P_ATM: Dec3 = Dec3(1013);

/// The leakage allowance (%) of a project that sets none (rule 14).
pub const LEAKAGE: Dec3 = Dec3(10_000);

/// The load share (%) warned above in a project that sets none (rule 14).
pub const LOAD_WARNING: Dec3 = Dec3(70_000);

/// The project's leakage allowance (%): `fluid.leakage`, else [`LEAKAGE`].
pub fn leakage(q: &Q) -> Dec3 {
    q.project().settings.fluid.leakage.unwrap_or(LEAKAGE)
}

/// The project's load share warned above (%): `fluid.load_warning`, else [`LOAD_WARNING`].
pub fn load_warning(q: &Q) -> Dec3 {
    q.project().settings.fluid.load_warning.unwrap_or(LOAD_WARNING)
}

/// `n / d` rounded half away from zero; `d` above 0.
fn div_round(n: i128, d: i128) -> i128 {
    if n >= 0 { (n + d / 2) / d } else { (n - d / 2) / d }
}

/// A free-air volume or flow in nanolitres as printed: litres to `decimals` (3 a cycle, 1 a minute), rounded half
/// away from zero, as a decimal of litres.
pub fn litres(nl: i64, decimals: u32) -> Dec3 {
    let step = 10i128.pow(6 + 3 - decimals.min(3));
    Dec3(i64::try_from(div_round(i128::from(nl), step) * (step / 1_000_000)).unwrap_or(i64::MAX))
}

/// A nominal flow in l/min as nl/min: its thousandths are ml/min, 10⁶ nl each.
fn nl_per_min(qn: Dec3) -> i128 {
    i128::from(qn.0) * 1_000_000
}

/// A force in millinewtons as printed: whole newtons.
pub fn newtons(mn: i64) -> Dec3 {
    Dec3(i64::try_from(div_round(i128::from(mn), 1000) * 1000).unwrap_or(i64::MAX))
}

/// `part` as a share of `whole` as printed: whole per cent; `None` where `whole` is not above 0.
pub fn percent(part: i128, whole: i128) -> Option<Dec3> {
    (whole > 0).then(|| Dec3(i64::try_from(div_round(part * 100, whole) * 1000).unwrap_or(i64::MAX)))
}

/// π/4·d² of a diameter, in µm² × 10¹²; `None` where it overflows.
fn area(d: Nm) -> Option<i128> {
    let um = div_round(i128::from(d.0), 1000);
    PI_E12.checked_mul(um.checked_mul(um)?).map(|a| a / 4)
}

/// The free air (nl) a swept volume `area` × `stroke` takes held at `p`: the volume at the compression ratio
/// (p + p_atm)/p_atm.
fn swept(area: i128, stroke: Nm, p: Dec3) -> Option<i64> {
    let s = div_round(i128::from(stroke.0), 1000);
    let n = area
        .checked_mul(s)?
        .checked_mul(i128::from(p.0) + i128::from(P_ATM.0))?;
    i64::try_from(div_round(n, E18 * i128::from(P_ATM.0))).ok()
}

/// The free air (nl) a tube of inner `area` and `length` takes, emptied to the atmosphere and filled to `p` again:
/// its volume times p/p_atm.
fn filled(area: i128, length: Nm, p: Dec3) -> Option<i64> {
    let l = div_round(i128::from(length.0), 1000);
    let n = area.checked_mul(l)?.checked_mul(i128::from(p.0))?;
    i64::try_from(div_round(n, E18 * i128::from(P_ATM.0))).ok()
}

/// The theoretical force (mN) of `p` on `area`: a pressure in bar being 0.1 N/mm².
fn force(area: i128, p: Dec3) -> Option<i64> {
    let n = area.checked_mul(i128::from(p.0))?;
    i64::try_from(div_round(n, 10_000_000_000_000_000_000)).ok()
}

/// The flow (nl/min) a piston of `area` moving at `speed` (mm/s) takes held at `p` (rule 12).
fn need(area: i128, speed: Dec3, p: Dec3) -> Option<i64> {
    // A speed in thousandths of mm/s is one in µm/s.
    let n = area
        .checked_mul(i128::from(speed.0))?
        .checked_mul(60)?
        .checked_mul(i128::from(p.0) + i128::from(P_ATM.0))?;
    i64::try_from(div_round(n, E18 * i128::from(P_ATM.0))).ok()
}

/// The pressures that reach a port (rule 2), in bar: the lowest and the highest, and the medium of the highest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortPressure {
    /// The lowest: the force's.
    pub low: Dec3,
    /// The highest: the air's.
    pub high: Dec3,
    /// The medium the highest is rooted in (the first key's where two give it).
    pub medium: Id<Medium>,
}

/// Why an actuator is listed and not counted (rule 11), in the order they are asked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotCounted {
    /// No medium reaches its ports: it stands under No medium.
    NoMedium,
    /// The medium that reaches its ports gives no working pressure (rule 2: a vacuum, a medium of another discipline, a
    /// pressure of 0 or less): it stands under No medium.
    NoPressure,
    /// It has no part.
    NoPart,
    /// Its part does not give every size it needs: the fields it lacks by path, in the order Edit part… opens them
    /// (piston diameter, stroke, rod diameter).
    NotSized(Vec<&'static str>),
    /// No cycles per minute are typed.
    NoCycles,
}

/// The nominal flow of a valve that drives an actuator (rule 12).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ValveFlow {
    /// The valve.
    pub valve: Id<Device>,
    /// Its standard nominal flow (l/min) at its working ports, the smaller where 2 and 4 differ; `None` where its part
    /// gives none.
    pub qn: Option<Dec3>,
}

/// One actuator's figures (rules 1 to 8 and 12).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActuatorAir {
    /// The actuator.
    pub device: Id<Device>,
    /// Its own part's copy; `None` without a part.
    pub part: Option<Id<Part>>,
    /// The piston diameter its part gives.
    pub piston: Option<Nm>,
    /// The rod diameter its part gives.
    pub rod: Option<Nm>,
    /// The stroke its part gives.
    pub stroke: Option<Nm>,
    /// Whether it is double-acting (rule 3).
    pub double: bool,
    /// The pressures at port A.
    pub a: Option<PortPressure>,
    /// The pressures at port B; `None` single-acting.
    pub b: Option<PortPressure>,
    /// The cycles per minute typed.
    pub cycles: Option<Dec3>,
    /// The load typed (N).
    pub load: Option<Dec3>,
    /// The speed typed (mm/s).
    pub speed: Option<Dec3>,
    /// The theoretical force advancing (mN).
    pub force_adv: Option<i64>,
    /// The theoretical force retracting (mN); `None` single-acting.
    pub force_retr: Option<i64>,
    /// The cylinder's free air per cycle (nl).
    pub cylinder: Option<i64>,
    /// Its working tubes' free air per cycle (nl).
    pub tubes: Option<i64>,
    /// The two together (nl).
    pub per_cycle: Option<i64>,
    /// Per minute at its cycles (nl/min).
    pub per_minute: Option<i64>,
    /// Whether a tube it counts is an estimate, or a tube of it counted nothing (no length, no inner diameter): its air
    /// prints after "≈".
    pub approx: bool,
    /// The flow its speed needs (nl/min).
    pub flow_needed: Option<i64>,
    /// The valves that drive it, in tag order, with their flows.
    pub valves: Vec<ValveFlow>,
    /// The supply it counts in: the medium of port A's highest pressure, else port B's.
    pub medium: Option<Id<Medium>>,
    /// Why it is not counted; `None` when it is.
    pub not_counted: Option<NotCounted>,
}

impl ActuatorAir {
    /// The pressures it works at: port A's and, double-acting, port B's together, the lowest and the highest.
    pub fn pressure(&self) -> Option<(Dec3, Dec3)> {
        [self.a, self.b]
            .into_iter()
            .flatten()
            .map(|p| (p.low, p.high))
            .reduce(|x, y| (x.0.min(y.0), x.1.max(y.1)))
    }

    /// Its load share as printed (whole per cent of its advancing force); `None` without a load or a force.
    pub fn load_share(&self) -> Option<Dec3> {
        percent(i128::from(self.load?.0), i128::from(self.force_adv?))
    }

    /// Whether its load is above `share` (%) of its advancing force (rule 5, EW-FL-018), before rounding.
    pub fn above(&self, share: Dec3) -> bool {
        match (self.load, self.force_adv) {
            // load (mN) × 100 000 > share (thousandths of a per cent) × force (mN).
            (Some(load), Some(f)) if f > 0 => {
                i128::from(load.0) * 100_000 > i128::from(share.0) * i128::from(f)
            }
            _ => false,
        }
    }

    /// The valves whose flow is below the flow its speed needs (rule 12, EW-FL-020), before rounding.
    pub fn short_valves(&self) -> impl Iterator<Item = &ValveFlow> {
        let need = self.flow_needed;
        self.valves.iter().filter(move |v| match (need, v.qn) {
            (Some(n), Some(qn)) => i128::from(n) > nl_per_min(qn),
            _ => false,
        })
    }
}

/// One air-preparation unit of a supply (rule 10).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnitAir {
    /// The unit.
    pub device: Id<Device>,
    /// Its standard nominal flow at its outlet (l/min); `None` where its part gives none.
    pub qn: Option<Dec3>,
    /// The air it passes (nl/min): the consumers its outlet reaches, leakage allowance included.
    pub passes: i64,
    /// Whether a consumer it passes prints "≈".
    pub approx: bool,
}

impl UnitAir {
    /// Whether it passes more than its nominal flow (EW-FL-019), before rounding.
    pub fn over(&self) -> bool {
        self.qn.is_some_and(|qn| i128::from(self.passes) > nl_per_min(qn))
    }

    /// The air it passes as a share of its nominal flow, as printed.
    pub fn share(&self) -> Option<Dec3> {
        percent(i128::from(self.passes), nl_per_min(self.qn?))
    }
}

/// One supply (rule 9): a pneumatic medium with its consumers and units.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Supply {
    /// The medium.
    pub medium: Id<Medium>,
    /// The actuators counted in it and those listed in it, in natural tag order.
    pub actuators: Vec<Id<Device>>,
    /// How many of them are counted.
    pub counted: usize,
    /// The sum of their air per minute (nl/min).
    pub demand: i64,
    /// The leakage allowance on it (nl/min).
    pub leakage: i64,
    /// The demand and the allowance (nl/min).
    pub total: i64,
    /// Whether a consumer counted prints "≈".
    pub approx: bool,
    /// Its units, in natural tag order.
    pub units: Vec<UnitAir>,
    /// The air its units pass that another supply counts, in natural order of that supply's name.
    pub elsewhere: Vec<Elsewhere>,
}

/// The air that the units of a supply pass to consumers another supply counts (rule 9): those behind a regulator with a
/// medium defined at its outlet, and those a second medium reaches with a higher pressure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Elsewhere {
    /// The medium of the supply that counts them.
    pub medium: Id<Medium>,
    /// Their air per minute (nl/min), leakage allowance included, as a unit passes it.
    pub air: i64,
    /// Whether one of them prints "≈".
    pub approx: bool,
}

/// The value of [`AirRows`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AirRowsV {
    /// Every actuator's figures.
    pub actuators: BTreeMap<Id<Device>, ActuatorAir>,
    /// The supplies, in natural order of the medium's name.
    pub supplies: Vec<Supply>,
    /// The actuators no pressure reaches, in natural tag order.
    pub no_medium: Vec<Id<Device>>,
    /// The project's leakage allowance (%).
    pub leakage: Dec3,
    /// The project's load share warned above (%).
    pub load_warning: Dec3,
}

impl AirRowsV {
    /// The supply of a medium.
    pub fn supply(&self, medium: Id<Medium>) -> Option<&Supply> {
        self.supplies.iter().find(|s| s.medium == medium)
    }

    /// The unit row of a device, with its supply's medium.
    pub fn unit(&self, device: Id<Device>) -> Option<(&Supply, &UnitAir)> {
        self.supplies
            .iter()
            .find_map(|s| s.units.iter().find(|u| u.device == device).map(|u| (s, u)))
    }
}

/// The paths of the piston diameter, the stroke and the rod diameter in a part: what Edit part… opens at.
pub const PISTON: &str = "sections.fluid.cylinder.piston";
/// The stroke's path.
pub const STROKE: &str = "sections.fluid.cylinder.stroke";
/// The rod diameter's path.
pub const ROD: &str = "sections.fluid.cylinder.rod";

/// Whether a role is an exhaust role (3, 5, 82, 84).
fn exhaust(role: &Option<FluidPortRole>) -> bool {
    matches!(
        role,
        Some(
            FluidPortRole::Exhaust3
                | FluidPortRole::Exhaust5
                | FluidPortRole::PilotExhaust82
                | FluidPortRole::PilotExhaust84
        )
    )
}

/// The nets the medium reaches from `start` along the paths of every switching position (doc 11 §5.3), never into
/// an exhaust port, the functions of `own` (the unit itself) not crossed.
fn downstream(q: &Q, start: EndpointKey, own: Id<Device>) -> BTreeSet<NetId> {
    let nets = q.get::<FluidNets>(());
    let functions = q.functions();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut queue: VecDeque<EndpointKey> = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        let (id, members) = match nets.net_of(at) {
            Some(n) => (n.id, n.members.clone()),
            None => match NetId::of([at]) {
                Some(id) => (id, vec![at]),
                None => continue,
            },
        };
        if !seen.insert(id) {
            continue;
        }
        for m in members {
            let EndpointKey::Cp(f, idx) = m else { continue };
            if functions.get(f).and_then(|x| x.device) == Some(own) {
                continue;
            }
            let cps = q.get::<FunctionCps>(f);
            for to in paths_from(q, f, idx, false) {
                if !cps.iter().any(|c| c.idx == to && exhaust(&c.port_role)) {
                    queue.push_back(EndpointKey::Cp(f, to));
                }
            }
        }
    }
    seen
}

/// The standard nominal flow (l/min) of a device's port ([`crate::port_data`]).
fn qn_at(q: &Q, (f, idx): (Id<Function>, u16)) -> Option<Dec3> {
    let cps = q.get::<FunctionCps>(f);
    let port = cps.iter().find(|c| c.idx == idx)?;
    crate::port_data(q, f, &port.designation).and_then(|d| d.qn)
}

/// `air_rows()` (doc 11 §5.7, §5.6): every actuator's pressures, forces, air and flow need, and every supply's
/// consumers, total and units. Policy Memo.
#[derive(Debug)]
pub struct AirRows;

impl Query for AirRows {
    type Key = ();
    type Value = AirRowsV;
    const FAMILY: &'static str = "air_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<AirRowsV> {
        let zones = q.get::<MediumZones>(());
        let mediums = q.table::<Medium>();
        let pneumatic = |m: Id<Medium>| {
            mediums
                .get(m)
                .is_some_and(|m| m.discipline == Discipline::Pneumatic)
        };
        let pressure_at = |at: EndpointKey| -> Option<PortPressure> {
            let net = node_net(q, at)?;
            let mut out: Option<PortPressure> = None;
            for (k, _) in zones.keys(net) {
                let Some(p) = k.pressure(q).filter(|p| p.0 > 0 && pneumatic(k.root())) else {
                    continue;
                };
                out = Some(match out {
                    None => PortPressure {
                        low: p,
                        high: p,
                        medium: k.root(),
                    },
                    Some(o) => PortPressure {
                        low: o.low.min(p),
                        high: o.high.max(p),
                        medium: if p > o.high { k.root() } else { o.medium },
                    },
                });
            }
            out
        };
        let leak = leakage(q);
        let warn = load_warning(q);
        let devices = q.devices();
        let parts = q.parts();
        let tag_key = |d: &Id<Device>| (natural_key(&short_tag(q, *d)), *d);

        // The actuators with their working ports, the advancing one and, where it acts both ways, the retracting one: each with the nets of its working
        // tubes.
        struct Working {
            device: Id<Device>,
            part: Option<Id<Part>>,
            sizes: Option<ew_schema::CylinderData>,
            double: bool,
            ports: [Option<(EndpointKey, BTreeSet<NetId>)>; 2],
        }
        let mut working: Vec<Working> = Vec::new();
        for (device, dev) in devices.iter() {
            if !crate::is_actuator(q, device) || !crate::is_fitted(q, device) {
                continue;
            }
            let own = crate::actuator_working_ports(q, device);
            let [a, b] = [0, 1].map(|k| own.get(k).map(|(f, idx)| EndpointKey::Cp(*f, *idx)));
            let part = dev.own_part().map(|u| u.part.copy);
            let sizes = part
                .and_then(|p| parts.get(p))
                .and_then(|p| p.item.sections.fluid.as_ref())
                .and_then(|f| f.cylinder.clone());
            let double = match sizes.as_ref().and_then(|c| c.acting.as_ref()) {
                Some(CylinderActing::Double) => true,
                Some(CylinderActing::Single) => false,
                _ => b.is_some(),
            };
            let chain = crate::parent_chain(q, device);
            let ports = [a, b.filter(|_| double)].map(|at| {
                at.map(|at| {
                    let reached: BTreeSet<NetId> = crate::fluid_reach(q, [at], &chain, true)
                        .into_iter()
                        .filter_map(|n| node_net(q, n))
                        .collect();
                    (at, reached)
                })
            });
            working.push(Working {
                device,
                part,
                sizes,
                double,
                ports,
            });
        }
        // A tube's net, served by the ports of several actuators, counts once in equal shares.
        let mut serving: BTreeMap<NetId, i128> = BTreeMap::new();
        for w in &working {
            for (_, nets) in w.ports.iter().flatten() {
                for n in nets {
                    *serving.entry(*n).or_default() += 1;
                }
            }
        }
        let tubes = q.get::<TubeRows>(());

        let mut actuators: BTreeMap<Id<Device>, ActuatorAir> = BTreeMap::new();
        for w in working {
            let dev = devices.get(w.device);
            let duty = dev.and_then(|d| d.duty.clone()).unwrap_or_default();
            let (piston, rod, stroke) = w
                .sizes
                .as_ref()
                .map_or((None, None, None), |c| (c.piston, c.rod, c.stroke));
            let [a, b] = w
                .ports
                .each_ref()
                .map(|p| p.as_ref().and_then(|(at, _)| pressure_at(*at)));
            let mut missing: Vec<&'static str> = Vec::new();
            if !piston.is_some_and(|n| n.0 > 0) {
                missing.push(PISTON);
            }
            if !stroke.is_some_and(|n| n.0 > 0) {
                missing.push(STROKE);
            }
            if w.double && rod.is_none() {
                missing.push(ROD);
            }
            let sized = missing.is_empty();
            let big = piston.filter(|_| sized).and_then(area);
            // The annulus: the piston less the rod, never below nothing.
            let ring = big.map(|p| (p - rod.and_then(area).unwrap_or(0)).max(0));
            let stroke = stroke.filter(|_| sized);
            let force_adv = big.zip(a).and_then(|(ar, p)| force(ar, p.low));
            let force_retr = ring
                .filter(|_| w.double)
                .zip(b)
                .and_then(|(ar, p)| force(ar, p.low));
            let cylinder = match (big, stroke) {
                (Some(big), Some(s)) if a.is_some() || b.is_some() => Some(
                    a.and_then(|p| swept(big, s, p.high)).unwrap_or(0)
                        + ring.zip(b).and_then(|(r, p)| swept(r, s, p.high)).unwrap_or(0),
                ),
                _ => None,
            };
            let mut approx = false;
            let tube_air = cylinder.map(|_| {
                let mut sum: i128 = 0;
                for (port, p) in w.ports.iter().zip([a, b]) {
                    let (Some((_, nets)), Some(p)) = (port, p) else {
                        continue;
                    };
                    for t in tubes.iter().filter(|t| t.net.is_some_and(|n| nets.contains(&n))) {
                        let share = t.net.and_then(|n| serving.get(&n)).copied().unwrap_or(1);
                        let inner = t.props.id.as_ref().map(|s| s.value).and_then(area);
                        match (t.length, inner) {
                            (TubeLength::Missing, _) | (_, None) => approx = true,
                            (length, Some(inner)) => {
                                approx |= !length.exact();
                                let v = length.value().and_then(|l| filled(inner, l, p.high));
                                sum += i128::from(v.unwrap_or(0)) * 1000 / share;
                            }
                        }
                    }
                }
                i64::try_from(div_round(sum, 1000)).unwrap_or(i64::MAX)
            });
            let per_cycle = cylinder.zip(tube_air).map(|(c, t)| c.saturating_add(t));
            let per_minute = per_cycle
                .zip(duty.cycles)
                .and_then(|(n, c)| i64::try_from(div_round(i128::from(n) * i128::from(c.0), 1000)).ok());
            let flow_needed = match (big, duty.speed) {
                (Some(big), Some(v)) if v.0 > 0 => [
                    a.and_then(|p| need(big, v, p.high)),
                    ring.filter(|_| w.double)
                        .zip(b)
                        .and_then(|(r, p)| need(r, v, p.high)),
                ]
                .into_iter()
                .flatten()
                .max(),
                _ => None,
            };
            let valves = crate::driving_valves(q, w.device)
                .into_iter()
                .map(|valve| {
                    let working = crate::ports_of_role(q, valve, |r| {
                        matches!(r, Some(FluidPortRole::Working2 | FluidPortRole::Working4))
                    });
                    ValveFlow {
                        valve,
                        qn: working.into_iter().filter_map(|at| qn_at(q, at)).min(),
                    }
                })
                .collect();
            let medium = a.or(b).map(|p| p.medium);
            // Without a pressure: whether a medium reaches a working port at all, else it gives none (rule 2).
            let reached = || {
                w.ports.iter().flatten().any(|(at, _)| {
                    node_net(q, *at).is_some_and(|n| zones.keys(n).any(|(k, _)| !k.is_exhaust()))
                })
            };
            let not_counted = if medium.is_none() {
                Some(if reached() {
                    NotCounted::NoPressure
                } else {
                    NotCounted::NoMedium
                })
            } else if w.part.is_none() {
                Some(NotCounted::NoPart)
            } else if !sized {
                Some(NotCounted::NotSized(missing))
            } else if duty.cycles.is_none() {
                Some(NotCounted::NoCycles)
            } else {
                None
            };
            actuators.insert(
                w.device,
                ActuatorAir {
                    device: w.device,
                    part: w.part,
                    piston,
                    rod,
                    stroke: w.sizes.as_ref().and_then(|c| c.stroke),
                    double: w.double,
                    a,
                    b,
                    cycles: duty.cycles,
                    load: duty.load,
                    speed: duty.speed,
                    force_adv,
                    force_retr,
                    cylinder,
                    tubes: tube_air,
                    per_cycle,
                    per_minute,
                    approx,
                    flow_needed,
                    valves,
                    medium,
                    not_counted,
                },
            );
        }

        // The units (rule 10): a device with a function whose categories hold AirPreparation and that has a port of
        // role 2, or hold Source; its outlet is that port, else its first plain one or port 1.
        type Unit = (Id<Device>, (Id<Function>, u16), NetId);
        let mut units: Vec<Unit> = Vec::new();
        for (device, _) in devices.iter() {
            let first = |takes: &dyn Fn(Option<&FluidPortRole>) -> bool| {
                crate::ports_of_role(q, device, takes).into_iter().next()
            };
            let outlet = first(&|r| r == Some(&FluidPortRole::Working2));
            let unit = q
                .idx()
                .functions_of_device(device)
                .filter_map(|f| q.functions().get(f).and_then(|x| q.fndefs().get(x.def)))
                .any(|d| {
                    let (c, g, k) = &d.item.category;
                    let holds = |s: &str| [c, g, k].iter().any(|x| x.as_str() == s);
                    (holds("AirPreparation") && outlet.is_some()) || holds("Source")
                });
            let outlet = outlet.or_else(|| {
                first(&|r| matches!(r, None | Some(FluidPortRole::Generic | FluidPortRole::Supply1)))
            });
            if let (true, Some((f, idx))) = (unit, outlet)
                && let Some(net) = node_net(q, EndpointKey::Cp(f, idx))
            {
                units.push((device, (f, idx), net));
            }
        }
        let port_nets: BTreeMap<Id<Device>, Vec<NetId>> = actuators
            .values()
            .filter(|a| a.not_counted.is_none())
            .map(|a| {
                let nets = (crate::actuator_working_ports(q, a.device).into_iter())
                    .filter_map(|(f, idx)| node_net(q, EndpointKey::Cp(f, idx)))
                    .collect();
                (a.device, nets)
            })
            .collect();
        let with_leak = |nl: i128| nl + nl * i128::from(leak.0) / 100_000;

        let mut supplies: Vec<Supply> = Vec::new();
        let media = q.get::<MediumRows>(());
        for row in media.iter() {
            let m = row.medium;
            // A supply gives a working pressure (rules 2 and 9): a vacuum's -0.9 bar or a pressure of 0 is none.
            if !pneumatic(m) || mediums.get(m).is_none_or(|x| x.p_nom.0 <= 0) {
                continue;
            }
            let mut members: Vec<Id<Device>> = actuators
                .values()
                .filter(|a| a.medium == Some(m))
                .map(|a| a.device)
                .collect();
            members.sort_by_key(tag_key);
            let counted: Vec<&ActuatorAir> = members
                .iter()
                .filter_map(|d| actuators.get(d))
                .filter(|a| a.not_counted.is_none())
                .collect();
            let demand: i128 = counted
                .iter()
                .map(|a| i128::from(a.per_minute.unwrap_or(0)))
                .sum();
            let total = with_leak(demand);
            let mut in_zone: Vec<&Unit> = units
                .iter()
                .filter(|(_, _, n)| zones.keys(*n).any(|(k, _)| k.root() == m && !k.is_exhaust()))
                .collect();
            in_zone.sort_by_key(|u| tag_key(&u.0));
            // The consumers of other supplies that its units reach.
            let mut others: BTreeMap<Id<Medium>, BTreeSet<Id<Device>>> = BTreeMap::new();
            let units = in_zone
                .into_iter()
                .map(|(device, at, _)| {
                    let reached = downstream(q, EndpointKey::Cp(at.0, at.1), *device);
                    let passed: Vec<&ActuatorAir> = actuators
                        .values()
                        .filter(|a| {
                            port_nets
                                .get(&a.device)
                                .is_some_and(|nets| nets.iter().any(|n| reached.contains(n)))
                        })
                        .collect();
                    for a in &passed {
                        if let Some(other) = a.medium.filter(|o| *o != m) {
                            others.entry(other).or_default().insert(a.device);
                        }
                    }
                    let sum: i128 = passed.iter().map(|a| i128::from(a.per_minute.unwrap_or(0))).sum();
                    UnitAir {
                        device: *device,
                        qn: qn_at(q, *at),
                        passes: i64::try_from(with_leak(sum)).unwrap_or(i64::MAX),
                        approx: passed.iter().any(|a| a.approx),
                    }
                })
                .collect();
            let elsewhere = (media.iter())
                .filter_map(|r| {
                    let of: Vec<&ActuatorAir> = (others.get(&r.medium)?.iter())
                        .filter_map(|d| actuators.get(d))
                        .collect();
                    let sum: i128 = of.iter().map(|a| i128::from(a.per_minute.unwrap_or(0))).sum();
                    Some(Elsewhere {
                        medium: r.medium,
                        air: i64::try_from(with_leak(sum)).unwrap_or(i64::MAX),
                        approx: of.iter().any(|a| a.approx),
                    })
                })
                .collect();
            supplies.push(Supply {
                medium: m,
                counted: counted.len(),
                demand: i64::try_from(demand).unwrap_or(i64::MAX),
                leakage: i64::try_from(total - demand).unwrap_or(i64::MAX),
                total: i64::try_from(total).unwrap_or(i64::MAX),
                approx: counted.iter().any(|a| a.approx),
                actuators: members,
                units,
                elsewhere,
            });
        }
        let mut no_medium: Vec<Id<Device>> = actuators
            .values()
            .filter(|a| a.medium.is_none())
            .map(|a| a.device)
            .collect();
        no_medium.sort_by_key(tag_key);
        Arc::new(AirRowsV {
            actuators,
            supplies,
            no_medium,
            leakage: leak,
            load_warning: warn,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The data sheets' figures, each from its inputs by hand (doc 11 §5.7 rules 4, 6 and 12).
    #[test]
    fn the_formulas_give_the_data_sheets_figures() {
        let mm = |n: i64| Nm(n * 1_000_000);
        let bar6 = Dec3(6000);
        // 32 mm at 6 bar: 0.6 N/mm² × π/4 × 32² mm² = 0.6 × 804.25 = 482.5 N; the ring with a 12 mm rod:
        // 0.6 × (804.25 − 113.10) = 414.7 N.
        let big = area(mm(32)).expect("an area");
        let ring = big - area(mm(12)).expect("an area");
        assert_eq!(newtons(force(big, bar6).expect("a force")), Dec3(483_000));
        assert_eq!(newtons(force(ring, bar6).expect("a force")), Dec3(415_000));
        // 63/20 × 200 mm at 6 bar: (3117.25 + 2803.09) mm² × 200 mm = 1.184068 l, × 7.013/1.013 = 8.1973 Nl.
        let big = area(mm(63)).expect("an area");
        let ring = big - area(mm(20)).expect("an area");
        let cycle = swept(big, mm(200), bar6).expect("air") + swept(ring, mm(200), bar6).expect("air");
        assert_eq!(litres(cycle, 3), Dec3(8_197));
        // A tube 6 mm inside, 3 m long, at 6 bar: 28.274 mm² × 3000 mm = 0.084823 l, × 6/1.013 = 0.50241 Nl.
        let tube = filled(area(mm(6)).expect("an area"), mm(3000), bar6).expect("air");
        assert_eq!(litres(tube, 3), Dec3(502));
        // 63 mm at 500 mm/s and 6 bar: 3117.25 mm² × 500 mm/s × 60 s = 93.52 l/min, × 7.013/1.013 = 647.4 Nl/min.
        let flow = need(big, Dec3(500_000), bar6).expect("a flow");
        assert_eq!(litres(flow, 0), Dec3(647_000));
        // 184.042 Nl/min (184 042 108 179 nl) prints to one decimal as 184.0.
        assert_eq!(litres(184_042_108_179, 1), Dec3(184_000));
        assert_eq!(percent(400, 483), Some(Dec3(83_000)));
    }

    /// Edit part… opens a not-sized actuator's part at a field the part's sheet declares.
    #[test]
    fn the_sizes_lacking_are_declared_fields() {
        for path in [PISTON, STROKE, ROD] {
            assert!(crate::part_fields::field(path).is_some(), "{path}");
        }
    }
}
