// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Media propagation and effective tube properties (doc 11 §5.3, §5.4): `medium_zones()` and `tube_props_of(line)`.
//!
//! **Propagation** seeds every medium definition (`medium_def`) at its CP's fluid net and follows, to a fixpoint,
//! every path of every switching position of every section of a function's valve model (a `flow` path from its
//! `from` CP to its `to` CP only, an `open` path both ways). A key reaching a port with an exhaust role (3, 5, 82,
//! 84) becomes `Exhaust(root)`; a key reaching the outlet of a regulator of a lower set pressure becomes
//! `Regulated(root, p)` (one set no lower passes it on: a regulator cannot raise the pressure), the vacuum port of an
//! ejector `Vacuum(root)`, both direct ([`transform_of`]); a medium defined in the outlet's net replaces the key made there
//! (doc 11 §2.5). The union over all positions describes what a port
//! *can* carry, which is what tube sizing and the pressure checks need; it never depends on a simulated state. A
//! net that no line or gallery joins is the CP alone. A definition whose CP or medium is gone seeds nothing.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::MlText;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, Endpoint, FluidPortRole, FluidTransform, Function, LibCopy, LineKind,
    Medium, MediumDef, Part, TempRange, TubeMaterial, TubeSpec, ValvePath,
};
use ew_units::{Dec3, Nm};

use crate::nets::NetId;
use crate::query::{Policy, Query};
use crate::{CpRef, FluidNets, FunctionCps, Q, set_on_tube, tube_of};

/// A medium as propagation carries it (doc 11 §2.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MediumKey {
    /// A project medium, seeded by a definition point.
    Defined(Id<Medium>),
    /// The root medium at a regulator's set pressure.
    Regulated(Id<Medium>, Dec3),
    /// Vacuum from the root medium (an ejector's vacuum port).
    Vacuum(Id<Medium>),
    /// Exhaust of the root medium.
    Exhaust(Id<Medium>),
}

impl MediumKey {
    /// The project medium it comes from.
    pub fn root(&self) -> Id<Medium> {
        match self {
            MediumKey::Defined(m)
            | MediumKey::Regulated(m, _)
            | MediumKey::Vacuum(m)
            | MediumKey::Exhaust(m) => *m,
        }
    }

    /// Whether it is an exhaust key.
    pub fn is_exhaust(&self) -> bool {
        matches!(self, MediumKey::Exhaust(_))
    }

    /// The pressure it carries (bar): a project medium's nominal pressure, a regulated key's; `None` for vacuum and
    /// exhaust, and for a medium that is gone.
    pub fn pressure(&self, q: &Q) -> Option<Dec3> {
        match self {
            MediumKey::Defined(m) => q.table::<Medium>().get(*m).map(|m| m.p_nom),
            MediumKey::Regulated(_, p) => Some(*p),
            MediumKey::Vacuum(_) | MediumKey::Exhaust(_) => None,
        }
    }

    /// The text it prints as where it stands, in a tube and at a source (doc 11 §8.4 rules 1 and 21): the medium and the
    /// pressure that stands there ("Compressed air, 4 bar" behind a regulator), in every language of the program and of
    /// the name, the pressure with the decimal mark of the list's quantities; "vacuum (from Compressed air)"; "exhaust".
    pub fn text(&self, q: &Q) -> MlText {
        let medium = q.table::<Medium>().get(self.root()).cloned();
        let name = medium.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        match self {
            MediumKey::Defined(_) | MediumKey::Regulated(..) => {
                let own = medium.map_or(Dec3::ZERO, |m| m.p_nom);
                crate::text::medium_standing(q, &name, own, self.pressure(q).unwrap_or(own))
            }
            MediumKey::Vacuum(_) => crate::text::in_languages(&crate::text::medium_vacuum(TextArg::Ml(name))),
            MediumKey::Exhaust(_) => crate::text::in_languages(&crate::text::medium_exhaust()),
        }
    }

    /// [`MediumKey::text`] for a reader: the same words, their pressure with the decimal mark of who writes them.
    pub fn standing(&self, q: &Q) -> Text {
        let medium = q.table::<Medium>().get(self.root());
        match (self.pressure(q), medium) {
            (Some(bar), Some(m)) if bar == m.p_nom => medium_words(q, m),
            (Some(bar), Some(m)) if bar != Dec3::ZERO => {
                let name = TextArg::Ml(crate::text::medium_alone(&m.name, m.p_nom));
                crate::text::medium_at(name, bar)
            }
            _ => Text::bare(TextArg::Ml(self.text(q))),
        }
    }

    /// It in words with its pressure, for a reader: "Compressed air, 6 bar"; "Compressed air, 6 bar → 4 bar"; "vacuum
    /// (from Compressed air, 6 bar)"; "exhaust".
    pub fn words(&self, q: &Q) -> Text {
        let root = || {
            let medium = q.table::<Medium>().get(self.root());
            medium.map_or_else(|| Text::bare(""), |m| medium_words(q, m))
        };
        match self {
            MediumKey::Defined(_) => root(),
            MediumKey::Regulated(_, p) => crate::text::medium_regulated(root(), *p),
            MediumKey::Vacuum(_) => crate::text::medium_vacuum(root()),
            MediumKey::Exhaust(_) => crate::text::medium_exhaust(),
        }
    }
}

/// A project medium in words: its name and its nominal pressure ("Compressed air, 6 bar"), the pressure with the decimal
/// mark of the language read, and once where the name ends in it ("Air 6 bar", "Lucht 2,5 bar").
pub fn medium_words(q: &Q, m: &Medium) -> Text {
    let name = crate::printed_text(q, &m.name);
    let ml = TextArg::Ml(m.name.clone());
    if m.p_nom == Dec3::ZERO || without_pressure(name, m.p_nom).is_some() {
        Text::bare(ml)
    } else {
        crate::text::medium_at(ml, m.p_nom)
    }
}

/// The name of a medium that ends in its nominal pressure `bar` ("Air 6 bar", "Lucht 2,5 bar"), without it; `None` for a
/// name that does not say it.
pub(crate) fn without_pressure(name: &str, bar: Dec3) -> Option<&str> {
    let pressure = format!("{bar} bar");
    [ew_l10n::render::decimal_with_comma(&pressure), pressure]
        .iter()
        .find_map(|p| name.strip_suffix(p.as_str()).filter(|n| n.ends_with([' ', ','])))
        .map(|n| n.trim_end_matches([' ', ',']))
}

/// How a key reached a net.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MediumOrigin {
    /// Set here: a definition point or a transform's outlet.
    Direct,
    /// Carried here along a path.
    Reached,
}

/// The effective medium of a net (doc 11 §5.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effective {
    /// No medium reaches it.
    None,
    /// The single non-exhaust key, else the exhaust key: where several media vent there, the first medium's.
    One(MediumKey),
    /// Several keys reach it (behind a shuttle valve): allowed, shown as "mixed".
    Mixed,
}

impl Effective {
    /// It in words with its pressure ([`MediumKey::words`]), "mixed" for several; `None` while no medium reaches it.
    pub fn words(&self, q: &Q) -> Option<Text> {
        match self {
            Effective::None => None,
            Effective::One(k) => Some(k.words(q)),
            Effective::Mixed => Some(text!("medium-mixed")),
        }
    }

    /// It as it stands ([`MediumKey::standing`]), "mixed" for several; `None` while no medium reaches it.
    pub fn standing(&self, q: &Q) -> Option<Text> {
        match self {
            Effective::One(k) => Some(k.standing(q)),
            other => other.words(q),
        }
    }

    /// The project medium it is as defined: neither regulated, a vacuum nor exhaust.
    pub fn defined(&self) -> Option<Id<Medium>> {
        match self {
            Effective::One(MediumKey::Defined(m)) => Some(*m),
            _ => None,
        }
    }
}

/// The value of [`MediumZones`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MediumZonesV {
    /// The keys of each net that carries one, by net ID.
    pub media: BTreeMap<NetId, BTreeSet<(MediumKey, MediumOrigin)>>,
    /// A node of each net of `media`: the first through which a key reached it.
    pub at: BTreeMap<NetId, EndpointKey>,
}

impl MediumZonesV {
    /// The keys of a net.
    pub fn keys(&self, net: NetId) -> impl Iterator<Item = &(MediumKey, MediumOrigin)> {
        self.media.get(&net).into_iter().flatten()
    }

    /// The effective medium of a net.
    pub fn effective(&self, net: NetId) -> Effective {
        let keys: BTreeSet<&MediumKey> = self.keys(net).map(|(k, _)| k).collect();
        let live: Vec<&MediumKey> = keys.iter().copied().filter(|k| !k.is_exhaust()).collect();
        match live.as_slice() {
            [one] => Effective::One((*one).clone()),
            [] => (keys.first()).map_or(Effective::None, |k| Effective::One((*k).clone())),
            _ => Effective::Mixed,
        }
    }

    /// The highest pressure a net can carry (bar): of its media and its regulated air, exhaust and vacuum aside.
    pub fn highest_pressure(&self, q: &Q, net: NetId) -> Option<Dec3> {
        self.keys(net).filter_map(|(k, _)| k.pressure(q)).max()
    }
}

/// The effective medium at a CP or a junction: the one answer to what a port or a line's end carries, which
/// Properties, the menus and the lists print and the checks read.
pub fn effective_at(q: &Q, at: EndpointKey) -> Effective {
    node_net(q, at).map_or(Effective::None, |n| q.get::<MediumZones>(()).effective(n))
}

/// The net of a CP: its fluid net's ID, else the CP alone.
pub fn node_net(q: &Q, at: EndpointKey) -> Option<NetId> {
    let nets = q.get::<FluidNets>(());
    nets.net_of(at).map(|n| n.id).or_else(|| NetId::of([at]))
}

/// The members of a net: the fluid net's members, else the node alone.
fn members_of(q: &Q, net: NetId, alone: &BTreeMap<NetId, EndpointKey>) -> Vec<EndpointKey> {
    let nets = q.get::<FluidNets>(());
    match nets.nets.binary_search_by(|n| n.id.cmp(&net)) {
        Ok(i) => nets.nets[i].members.clone(),
        Err(_) => alone.get(&net).copied().into_iter().collect(),
    }
}

/// What a function makes of the medium that crosses it (doc 11 §2.5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediumTransform {
    /// A pressure regulator.
    Regulator {
        /// The CP of its outlet.
        outlet: u16,
        /// Its set pressure (bar): the device's, else its part's; `None` while neither gives one, when the outlet
        /// carries what its inlet does.
        set: Option<Dec3>,
    },
    /// An ejector.
    Ejector {
        /// The CP of its vacuum port.
        vacuum: u16,
    },
}

/// What a function makes of the medium that crosses it: a pressure regulator or a service unit sets the pressure at its
/// outlet, the port of role 2, and an ejector makes a vacuum at its consumer port, each known by the function's
/// category; the first part of its device that names such a port decides before it (doc 11 §2.6).
pub fn transform_of(q: &Q, f: Id<Function>) -> Option<MediumTransform> {
    let function = q.functions().get(f)?;
    let dev = q.devices().get(function.device?)?;
    let parts = q.parts();
    let cps = q.get::<FunctionCps>(f);
    // A part names a port as its own data do, not by the name an override of the function prints; a part whose pins
    // were named anew since is read by the port's role.
    let named = |port: &str| {
        let is = |c: &&crate::Cp| match c.overridden {
            true => crate::base_cp_designation(q, f, c.idx).as_deref() == Some(port),
            false => c.designation == port,
        };
        cps.iter().find(is).map(|c| c.idx)
    };
    let of_role = |role: FluidPortRole| {
        let mut of = cps.iter().filter(|c| c.port_role.as_ref() == Some(&role));
        of.next().map(|c| c.idx)
    };
    let typed = dev.duty.as_ref().and_then(|d| d.set_pressure);
    let (class, group, _) = &q.fndefs().get(function.def)?.item.category;
    let of_function = match (class.as_str(), group.as_str()) {
        ("AirPreparation", "Regulator" | "ServiceUnit") => {
            of_role(FluidPortRole::Working2).map(|outlet| MediumTransform::Regulator { outlet, set: None })
        }
        ("Vacuum", "Ejector") => {
            of_role(FluidPortRole::Consumer).map(|vacuum| MediumTransform::Ejector { vacuum })
        }
        _ => None,
    };
    let of_part = (dev.parts.iter()).find_map(|u| {
        let fluid = parts.get(u.part.copy)?.item.sections.fluid.as_ref()?;
        match (fluid.transform.as_ref()?, of_function) {
            (FluidTransform::Regulator { outlet, p_set }, of) => Some(MediumTransform::Regulator {
                outlet: named(outlet.as_str()).or(match of {
                    Some(MediumTransform::Regulator { outlet, .. }) => Some(outlet),
                    _ => None,
                })?,
                set: Some(*p_set),
            }),
            (FluidTransform::Ejector { vacuum }, of) => Some(MediumTransform::Ejector {
                vacuum: named(vacuum.as_str()).or(match of {
                    Some(MediumTransform::Ejector { vacuum }) => Some(vacuum),
                    _ => None,
                })?,
            }),
            (FluidTransform::Unknown(_), _) => None,
        }
    });
    Some(match of_part.or(of_function)? {
        MediumTransform::Regulator { outlet, set } => MediumTransform::Regulator {
            outlet,
            set: typed.or(set).filter(|p| p.0 > 0),
        },
        ejector @ MediumTransform::Ejector { .. } => ejector,
    })
}

/// Whether a device regulates a pressure: a function of it is a regulator's ([`transform_of`]).
pub fn is_regulator(q: &Q, device: Id<Device>) -> bool {
    q.idx()
        .functions_of_device(device)
        .any(|f| matches!(transform_of(q, f), Some(MediumTransform::Regulator { .. })))
}

/// A regulator that nobody has set, whose inlet a pressure reaches: the outlet and the pressure counted there, the
/// inlet's; `None` for one that is set, one whose outlet has a medium of its own and one without a pressure.
pub fn unset_regulator(q: &Q, device: Id<Device>) -> Option<(CpRef, Dec3)> {
    let zones = q.get::<MediumZones>(());
    q.idx().functions_of_device(device).find_map(|f| {
        let Some(MediumTransform::Regulator { outlet, set: None }) = transform_of(q, f) else {
            return None;
        };
        let net = node_net(q, EndpointKey::Cp(f, outlet))?;
        if zones.keys(net).any(|(_, o)| *o == MediumOrigin::Direct) {
            return None;
        }
        let highest = zones.highest_pressure(q, net);
        highest.filter(|p| p.0 > 0).map(|p| (CpRef::new(f, outlet), p))
    })
}

/// What stands behind a regulator instead of its set pressure ([`idle_regulator`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overruled {
    /// The pressure that reaches its inlet (bar), lower than the set pressure.
    Inlet(Dec3),
    /// Another medium than its inlet's, defined at its outlet.
    Medium(Id<Medium>),
}

/// A regulator whose set pressure changes nothing: the set pressure and what stands behind it instead, a medium defined
/// at its outlet with another pressure or the lower pressure at its inlet; `None` for one that regulates, one without a
/// set pressure ([`unset_regulator`]) and one that no pressure reaches.
pub fn idle_regulator(q: &Q, device: Id<Device>) -> Option<(Dec3, Overruled)> {
    let zones = q.get::<MediumZones>(());
    let media = q.table::<Medium>();
    q.idx().functions_of_device(device).find_map(|f| {
        let Some(MediumTransform::Regulator {
            outlet,
            set: Some(set),
        }) = transform_of(q, f)
        else {
            return None;
        };
        let inlets: Vec<NetId> = (q.get::<FunctionCps>(f).iter())
            .filter(|c| c.idx != outlet && paths_from(q, f, c.idx, false).contains(&outlet))
            .filter_map(|c| node_net(q, EndpointKey::Cp(f, c.idx)))
            .collect();
        let feeds = |m: Id<Medium>| inlets.iter().any(|n| zones.keys(*n).any(|(k, _)| k.root() == m));
        let behind = node_net(q, EndpointKey::Cp(f, outlet))?;
        let given = zones.keys(behind).find_map(|(k, o)| match k {
            MediumKey::Defined(m) if *o == MediumOrigin::Direct && !feeds(*m) => Some(*m),
            _ => None,
        });
        if let Some(m) = given {
            let other = media.get(m).is_some_and(|m| m.p_nom != set);
            return other.then_some((set, Overruled::Medium(m)));
        }
        let inlet = inlets
            .iter()
            .filter_map(|n| zones.highest_pressure(q, *n))
            .max()?;
        (inlet < set).then_some((set, Overruled::Inlet(inlet)))
    })
}

/// The CPs a key at CP `idx` of function `f` moves to along the paths of its FnDef's valve model, in CP order; with
/// `both_ways` also against a path's flow (a check valve crossed from its outlet), as N-FL-4's walk does.
pub(crate) fn paths_from(q: &Q, f: Id<Function>, idx: u16, both_ways: bool) -> Vec<u16> {
    let Some(def) = q.functions().get(f).and_then(|x| q.fndefs().get(x.def)) else {
        return Vec::new();
    };
    let Some(model) = def.item.valve_model.as_ref() else {
        return Vec::new();
    };
    let mut out = BTreeSet::new();
    for section in &model.sections {
        for pos in &section.positions {
            for p in &pos.paths {
                match p {
                    ValvePath::Flow { from, to } if *from == idx => {
                        out.insert(*to);
                    }
                    ValvePath::Flow { from, to } if both_ways && *to == idx => {
                        out.insert(*from);
                    }
                    ValvePath::Open { a, b } if *a == idx => {
                        out.insert(*b);
                    }
                    ValvePath::Open { a, b } if *b == idx => {
                        out.insert(*a);
                    }
                    _ => {}
                }
            }
        }
    }
    out.into_iter().collect()
}

/// `medium_zones()` (doc 11 §5.3, FR-FLU-009): the media every fluid net can carry. Deterministic: definitions in ID
/// order, a queue in net-ID order. Policy Memo.
#[derive(Debug)]
pub struct MediumZones;

impl Query for MediumZones {
    type Key = ();
    type Value = MediumZonesV;
    const FAMILY: &'static str = "medium_zones";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<MediumZonesV> {
        let mut media: BTreeMap<NetId, BTreeSet<(MediumKey, MediumOrigin)>> = BTreeMap::new();
        let mut alone: BTreeMap<NetId, EndpointKey> = BTreeMap::new();
        let mediums = q.table::<Medium>();
        let mut defs: Vec<(Id<MediumDef>, Endpoint, Id<Medium>)> = q
            .table::<MediumDef>()
            .iter()
            .map(|(id, d)| (id, d.at.clone(), d.medium))
            .collect();
        defs.sort_by_key(|d| d.0);
        let mut queue: BTreeSet<NetId> = BTreeSet::new();
        // The media defined in a net: at a regulator's or an ejector's outlet there they replace what is made of
        // another medium; one of the very medium made there joins its inlet with its outlet, which EW-FL-005 reports.
        let mut defined: BTreeMap<NetId, BTreeSet<Id<Medium>>> = BTreeMap::new();
        for (_, at, m) in defs {
            let Some(at) = EndpointKey::of(&at) else { continue };
            if !mediums.contains(m) || !exists(q, at) {
                continue;
            }
            let Some(net) = node_net(q, at) else { continue };
            alone.entry(net).or_insert(at);
            defined.entry(net).or_default().insert(m);
            if media
                .entry(net)
                .or_default()
                .insert((MediumKey::Defined(m), MediumOrigin::Direct))
            {
                queue.insert(net);
            }
        }
        let mut queue: VecDeque<NetId> = queue.into_iter().collect();
        while let Some(n) = queue.pop_front() {
            let keys: Vec<MediumKey> = media
                .get(&n)
                .map(|s| {
                    s.iter()
                        .map(|(k, _)| k.clone())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect()
                })
                .unwrap_or_default();
            for member in members_of(q, n, &alone) {
                let EndpointKey::Cp(f, idx) = member else { continue };
                let targets = paths_from(q, f, idx, false);
                if targets.is_empty() {
                    continue;
                }
                let cps = q.get::<FunctionCps>(f);
                let transform = transform_of(q, f);
                let made_at = match transform {
                    Some(MediumTransform::Regulator { outlet, .. }) => Some(outlet),
                    Some(MediumTransform::Ejector { vacuum }) => Some(vacuum),
                    None => None,
                };
                for to in targets {
                    let Some(cp) = cps.iter().find(|c| c.idx == to) else {
                        continue;
                    };
                    let at = EndpointKey::Cp(f, to);
                    let Some(net) = node_net(q, at) else { continue };
                    let replaced = (made_at == Some(to)).then(|| defined.get(&net)).flatten();
                    alone.entry(net).or_insert(at);
                    for k in &keys {
                        let root = k.root();
                        if replaced.is_some_and(|media| !media.contains(&root)) {
                            continue;
                        }
                        let (key, origin) = match (transform, k.pressure(q)) {
                            // A regulator cannot raise the pressure: set at its inlet's or above, it passes on what
                            // reaches it (doc 11 §5.7 rule 2).
                            (
                                Some(MediumTransform::Regulator {
                                    outlet,
                                    set: Some(set),
                                }),
                                Some(inlet),
                            ) if outlet == to && set < inlet => {
                                (MediumKey::Regulated(root, set), MediumOrigin::Direct)
                            }
                            (Some(MediumTransform::Ejector { vacuum }), Some(_)) if vacuum == to => {
                                (MediumKey::Vacuum(root), MediumOrigin::Direct)
                            }
                            _ if matches!(
                                cp.port_role,
                                Some(
                                    FluidPortRole::Exhaust3
                                        | FluidPortRole::Exhaust5
                                        | FluidPortRole::PilotExhaust82
                                        | FluidPortRole::PilotExhaust84
                                )
                            ) =>
                            {
                                (MediumKey::Exhaust(root), MediumOrigin::Reached)
                            }
                            _ => (k.clone(), MediumOrigin::Reached),
                        };
                        if media.entry(net).or_default().insert((key, origin)) && !queue.contains(&net) {
                            queue.push_back(net);
                        }
                    }
                }
            }
        }
        alone.retain(|n, _| media.contains_key(n));
        Arc::new(MediumZonesV { media, at: alone })
    }
}

/// Whether an endpoint names a live CP or junction.
fn exists(q: &Q, at: EndpointKey) -> bool {
    match at {
        EndpointKey::Cp(f, idx) => q.get::<FunctionCps>(f).iter().any(|c| c.idx == idx),
        EndpointKey::Junction(j) => q.junctions().contains(j),
    }
}

/// Where one value of an effective tube specification comes from (doc 11 §5.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TubeSource {
    /// Level 1: the project's default tube.
    Project,
    /// Level 2: the medium of the line's net.
    Medium(Id<Medium>),
    /// Level 3: the effective tube part's data.
    Part(Id<Part>),
    /// Level 4: the line's own override.
    Override,
}

/// One value of an effective tube specification with its source.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sourced<T> {
    /// The value.
    pub value: T,
    /// Where it comes from.
    pub source: TubeSource,
}

/// The effective tube specification of a line (doc 11 §5.4, FR-FLU-010): each value from the highest level that
/// sets it, with its source; `None` where no level sets it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TubeProps {
    /// The outer diameter.
    pub od: Option<Sourced<Nm>>,
    /// The inner diameter.
    pub id: Option<Sourced<Nm>>,
    /// The material.
    pub material: Option<Sourced<TubeMaterial>>,
    /// The colour.
    pub colour: Option<Sourced<ew_schema::ColourSpec>>,
    /// The tube part.
    pub part: Option<Sourced<Id<Part>>>,
    /// The pressure rating (bar).
    pub p_rating: Option<Sourced<Dec3>>,
    /// The temperature range.
    pub t_range: Option<Sourced<TempRange>>,
    /// The effective medium of the line's net.
    pub medium: Option<MediumKey>,
    /// Whether several media reach the line's net.
    pub mixed: bool,
}

impl TubeProps {
    /// Whether the specification is complete enough to cut a tube: outer and inner diameter and material (EW-FL-007).
    pub fn is_specified(&self) -> bool {
        self.od.is_some() && self.id.is_some() && self.material.is_some()
    }

    /// "6×4" in millimetres; empty without both diameters.
    pub fn size_text(&self) -> String {
        match (&self.od, &self.id) {
            (Some(od), Some(id)) => format!(
                "{}×{}",
                crate::text::mm_micro(od.value),
                crate::text::mm_micro(id.value)
            ),
            _ => String::new(),
        }
    }
}

/// The default tube of a medium for a line kind: its `line_kind_tubes` entry, else its default tube.
fn medium_tube(m: &Medium, kind: &LineKind) -> TubeSpec {
    m.line_kind_tubes
        .iter()
        .find(|t| &t.line_kind == kind)
        .map(|t| t.tube.clone())
        .unwrap_or_else(|| m.default_tube.clone())
}

/// `tube_props_of(line)` (doc 11 §5.4): the effective tube specification of a fluid line; the default for a line that
/// is no fluid line. Policy Memo.
#[derive(Debug)]
pub struct TubePropsOf;

impl Query for TubePropsOf {
    type Key = Id<Connection>;
    type Value = TubeProps;
    const FAMILY: &'static str = "tube_props_of";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Connection>) -> Arc<TubeProps> {
        // A line of a tube over several lines has the tube's values: its own line's kind, and what is set on the tube.
        let own = tube_of(q, *key).map_or(*key, |t| t.id);
        let Some(c) = q.connections().get(own) else {
            return Arc::new(TubeProps::default());
        };
        let ConnectionKind::Fluid(line) = &c.kind else {
            return Arc::new(TubeProps::default());
        };
        let set_here = set_on_tube(q, own).tube;
        let mut out = TubeProps::default();
        let net = EndpointKey::of(&c.a).and_then(|a| node_net(q, a));
        let medium = match net.map(|n| q.get::<MediumZones>(()).effective(n)) {
            Some(Effective::One(k)) => Some(k),
            Some(Effective::Mixed) => {
                out.mixed = true;
                None
            }
            _ => None,
        };
        out.medium = medium.clone();
        let project = q.project().settings.fluid.default_tube.clone();
        let level2 = medium
            .as_ref()
            .and_then(|k| q.table::<Medium>().get(k.root()).map(|m| (k.root(), m.clone())));
        // Level by level, lowest first; each later level replaces what it sets.
        let set = |spec: &TubeSpec, source: TubeSource, out: &mut TubeProps| {
            if let Some(v) = spec.od {
                out.od = Some(Sourced {
                    value: v,
                    source: source.clone(),
                });
            }
            if let Some(v) = spec.id {
                out.id = Some(Sourced {
                    value: v,
                    source: source.clone(),
                });
            }
            if let Some(v) = &spec.material {
                out.material = Some(Sourced {
                    value: v.clone(),
                    source: source.clone(),
                });
            }
            if let Some(v) = &spec.colour {
                out.colour = Some(Sourced {
                    value: v.clone(),
                    source: source.clone(),
                });
            }
            if let Some(v) = &spec.part {
                out.part = Some(Sourced {
                    value: v.copy,
                    source: source.clone(),
                });
            }
            if let Some(v) = spec.p_rating {
                out.p_rating = Some(Sourced {
                    value: v,
                    source: source.clone(),
                });
            }
            if let Some(v) = &spec.t_range {
                out.t_range = Some(Sourced {
                    value: v.clone(),
                    source,
                });
            }
        };
        set(&project, TubeSource::Project, &mut out);
        if let Some((id, m)) = &level2 {
            if let Some(colour) = &m.colour {
                out.colour = Some(Sourced {
                    value: colour.clone(),
                    source: TubeSource::Medium(*id),
                });
            }
            set(
                &medium_tube(m, &line.line_kind),
                TubeSource::Medium(*id),
                &mut out,
            );
        }
        // Level 3: the override's part, else the part the lower levels give.
        let part = set_here
            .part
            .as_ref()
            .map(|p| p.copy)
            .or(out.part.as_ref().map(|p| p.value));
        if let Some(data) = part.and_then(|p| {
            q.table::<LibCopy<Part>>()
                .get(p)
                .and_then(|c| c.item.sections.fluid.as_ref()?.tube.clone())
                .map(|t| (p, t))
        }) {
            let (p, t) = data;
            let spec = TubeSpec {
                od: t.od,
                id: t.id,
                material: t.material,
                colour: t.colour,
                part: None,
                p_rating: t.p_rating,
                t_range: t.t_range,
                extra: Default::default(),
            };
            set(&spec, TubeSource::Part(p), &mut out);
        }
        set(&set_here, TubeSource::Override, &mut out);
        // Match (material, od, id) against workshop-stock PartKind::Tube when no tube part was explicitly named.
        if out.part.is_none() {
            if let (Some(mat), Some(od), Some(id)) = (&out.material, &out.od, &out.id) {
                let parts = q.table::<LibCopy<Part>>();
                if let Some((stock_id, t)) = q.project().settings.workshop.stock.iter().find_map(|r| {
                    let c = parts.get(r.copy)?;
                    if c.item.kind != ew_schema::PartKind::Tube {
                        return None;
                    }
                    let t = c.item.sections.fluid.as_ref()?.tube.as_ref()?;
                    (t.material.as_ref() == Some(&mat.value)
                        && t.od == Some(od.value)
                        && t.id == Some(id.value))
                    .then(|| (r.copy, t.clone()))
                }) {
                    out.part = Some(Sourced {
                        value: stock_id,
                        source: TubeSource::Part(stock_id),
                    });
                    if out.colour.is_none() {
                        if let Some(c) = t.colour {
                            out.colour = Some(Sourced {
                                value: c,
                                source: TubeSource::Part(stock_id),
                            });
                        }
                    }
                    if out.p_rating.is_none() {
                        if let Some(p) = t.p_rating {
                            out.p_rating = Some(Sourced {
                                value: p,
                                source: TubeSource::Part(stock_id),
                            });
                        }
                    }
                    if out.t_range.is_none() {
                        if let Some(r) = t.t_range {
                            out.t_range = Some(Sourced {
                                value: r,
                                source: TubeSource::Part(stock_id),
                            });
                        }
                    }
                }
            }
        }
        Arc::new(out)
    }
}
