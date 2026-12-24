// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Effective wire properties with provenance: `wire_props_of(potential)`, `wire_props(conn)` (ARCH §6.4,
//! doc 08 §4, D-08).
//!
//! # The chain (doc 08 §4.1, doc 03 §9.5)
//!
//! Each property takes the value of the highest level that sets it, with its provenance:
//!
//! | Level | Source | [`PropSource`] |
//! |---|---|---|
//! | 7 | CDP: the wire's merged `Connection.overrides` | `Override` |
//! | 6 | intrinsic: the `Conductor` of a core | `Conductor` |
//! | 5, 4 | `NetDef` (1.0; no record in this format) | — |
//! | 3 | `PotentialDef.props`, first definition in ID order that sets the member | `PotentialDef` |
//! | 2 | profile rule: colour row × size row, PE-class and bond rules | `ColourRow`, `SizeRow` |
//! | 0 | the built-in defaults of the derivation profile, when the project has no profile | `BuiltIn` |
//!
//! [`pick`] is the precedence engine: the first level, from the top, that has a value. One exception: a cable's
//! core takes the cross-section and colour its conductor states over an override on the wire, since a wire in a cable
//! is that core; they are changed at the cable.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::Ident;
use ew_model::EndpointKey;
use ew_schema::{
    AcDc, CircuitClass, ColourSpec, Conductor, Connection, Csa, Device, Function, PartRef, PotentialDef,
    PotentialType, WireProps,
};

use crate::potentials::{PotentialId, potential_id_at, potential_part};
use crate::profile;
use crate::query::{Policy, Query};
use crate::settings;
use crate::supply::{current_of, currents_differ};
use crate::wire_profile::{
    Attrs, ProfileKey, ProfileRow, ProfileRowFor, attrs_of, builtin_colour_for, builtin_csa, csa_raised,
    own_class,
};
use crate::wires::{EndKind, OverrideSources, PhysicalWire, PhysicalWiresOf, WireEnd};
use crate::{FunctionCps, Q};

/// Which size rule gave a level-2 cross-section (doc 08 §4.2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SizeRule {
    /// The potential's circuit class.
    Class,
    /// A PE wire: the highest class at its two ends (FR-CON-038).
    PeHighestAtEnds,
    /// A bond wire: the class of its non-PE potential.
    Bond,
    /// The rating of the device that protects the wire: the class's cross-section carries less than its
    /// rated current, so the current table's least cross-section that carries it; the size row's `profile` is the
    /// table's key.
    Rating {
        /// The protecting device.
        device: Id<Device>,
        /// Its rated current in A.
        current: ew_units::Dec3,
        /// Of a return, whose largest feeder the device protects ([`ReturnRating`]): whether it carries other circuits
        /// too ([`Returned::several`]). `None` of a wire behind the device.
        returns: Option<bool>,
    },
}

/// Where an effective value comes from (D-08).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PropSource {
    /// Level 7: the override on this constituent connection (the one that carries the value, which need not
    /// be the wire's carrier: a shared star feed arm, the other leg of an interruption-point pair).
    Override(Id<Connection>),
    /// Level 6: the conductor of a core.
    Conductor(Id<Conductor>),
    /// Level 3: a potential definition.
    PotentialDef(Id<PotentialDef>),
    /// Level 2: row `row` (0-based, cover-table order) of the colour profile `profile` (its key).
    ColourRow {
        /// The profile key.
        profile: String,
        /// The row index.
        row: usize,
    },
    /// Level 2: the size row of `class` of the size profile `profile` (its key), chosen by `rule`.
    SizeRow {
        /// The profile key.
        profile: String,
        /// The circuit class of the row.
        class: CircuitClass,
        /// The rule that chose the class.
        rule: SizeRule,
    },
    /// Level 0: the built-in defaults of the derivation profile `profile` (its version).
    BuiltIn {
        /// The derivation profile version.
        profile: String,
    },
}

impl PropSource {
    /// The level of the chain (doc 08 §4.1); 0 for the built-in defaults.
    pub fn level(&self) -> u8 {
        match self {
            PropSource::Override(_) => 7,
            PropSource::Conductor(_) => 6,
            PropSource::PotentialDef(_) => 3,
            PropSource::ColourRow { .. } | PropSource::SizeRow { .. } => 2,
            PropSource::BuiltIn { .. } => 0,
        }
    }
}

/// A value with its provenance.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Prov<T> {
    /// The value.
    pub value: T,
    /// Where it comes from.
    pub source: PropSource,
}

impl<T> Prov<T> {
    /// `value` from `source`.
    pub fn new(value: T, source: PropSource) -> Prov<T> {
        Prov { value, source }
    }

    /// The level of its source.
    pub fn level(&self) -> u8 {
        self.source.level()
    }
}

/// The precedence engine: the candidates of one property, one per level, highest level first; the first
/// that is set wins.
///
/// ```
/// use ew_derive::{Prov, PropSource, pick};
///
/// let csa = pick([None, Some(Prov::new(15, PropSource::BuiltIn { profile: "1".into() }))]);
/// assert_eq!(csa.map(|p| p.value), Some(15));
/// ```
pub fn pick<T>(levels: impl IntoIterator<Item = Option<Prov<T>>>) -> Option<Prov<T>> {
    levels.into_iter().flatten().next()
}

/// The effective properties of one physical wire (doc 08 §4.1 "Fields").
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EffectiveProps {
    /// Cross-section.
    pub csa: Option<Prov<Csa>>,
    /// Colour.
    pub colour: Option<Prov<ColourSpec>>,
    /// Wire part.
    pub wire_part: Option<Prov<PartRef>>,
    /// Insulation type.
    pub insulation: Option<Prov<Ident>>,
    /// Wire function.
    pub function: Option<Prov<Ident>>,
    /// Shielded.
    pub shielded: Option<Prov<bool>>,
    /// Twisted.
    pub twisted: Option<Prov<bool>>,
    /// The circuit class the level-2 size rule used, if it ran.
    pub class: Option<CircuitClass>,
}

/// The value of [`WirePropsOf`]: the effective properties of every physical wire of a potential.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WirePropsMap {
    /// By wire ID (the carrier connection).
    pub wires: BTreeMap<Id<Connection>, EffectiveProps>,
    /// For each constituent connection, the wires it belongs to (two for a shared star feed arm).
    pub by_connection: BTreeMap<Id<Connection>, Vec<Id<Connection>>>,
}

/// `wire_props_of(potential)` (doc 08 §4). Initial policy Memo (ARCH §6.4).
///
/// # Readings
///
/// - **Potential of a wire.** Levels 3 and 2 read the key potential. A bond wire (carried by a bond's `via`)
///   belongs to both potentials of the bond, so its result must not depend on the key: level 3 reads the
///   definitions of both potentials in `PhysicalWire::potentials` order, and level 2 follows the bond rule
///   (the PE colour row, the class of the non-PE potential, [`SizeRule::Bond`]).
/// - **Merged 0 V/PE potential** (doc 08 §3.6, doc 16a §7.5). A potential without a
///   bond that holds a definition of type PE while another definition's type applies (two typed definitions
///   merged by a plain wire: the natural order names it 0V and gives it type M) shows the PE colour, not the
///   colour of its name: the level-3 colour comes from its PE definitions only, and levels 2 and 0 take the
///   colour of a PE potential. The cross-section and the class keep the applied type. EW-POT-001 reports the
///   type conflict (its canvas colour, which overrides this one, comes with the canvas's potential colours).
/// - **PE rule.** A wire whose potential has class `Pe` takes the highest class at its two ends
///   (`Mains > Control > Analogue > Bus`, `Pe` and unknown classes ignored; no class found: `Control`):
///   at a device end the potentials of every CP of every function of the device, at a terminal end the
///   potentials of every CP of every terminal of its strip, an external or open end nothing. The class of
///   a device or a strip is the memo [`EndClass`], so a strip is read once whatever the number of wires
///   that end on it.
/// - **Profiles.** The profile is read only through queries: [`ProfileRowFor`] (class, colour row and size
///   row of an attribute set) and, for the level-0 version string, the pinned-profile settings member. A colour-profile edit re-executes the potentials
///   whose row changed and no others; the project row itself is read by no wire-property query.
/// - **Class.** [`EffectiveProps::class`] is the class the size rule resolved for the wire, set whenever
///   the wire has a potential, whichever level then supplied the cross-section.
/// - **Cores.** The profile never recolours a core; a core without a conductor colour takes the built-in
///   colour. Its cross-section comes from the conductor first, then the rules. A shield takes its
///   cross-section and its colour from its conductor (or an override) only: none where the cable's part states none.
/// - **No row.** A colour row that no potential attribute matches, or a class without a size row, leaves
///   level 2 unset and the value falls to the built-in default.
#[derive(Debug)]
pub struct WirePropsOf;

impl Query for WirePropsOf {
    type Key = PotentialId;
    type Value = WirePropsMap;
    const FAMILY: &'static str = "wire_props_of";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PotentialId) -> Arc<WirePropsMap> {
        let physical = q.get::<PhysicalWiresOf>(*key);
        let ctx = Ctx {
            q,
            version: profile::resolve(&settings::profile_key(q)).0.version.clone(),
        };
        let mut map = WirePropsMap::default();
        for wire in &physical.wires {
            for c in &wire.constituents {
                let wires = map.by_connection.entry(*c).or_default();
                wires.push(wire.id);
            }
            map.wires.insert(wire.id, ctx.props_of(wire, *key));
        }
        for wires in map.by_connection.values_mut() {
            wires.sort();
            wires.dedup();
        }
        Arc::new(map)
    }
}

/// The effective properties of `wire` (a physical wire of the potential `key`) with its level-7 values (the CDP
/// overrides) left out: what each property would be without the override (EW-POT-016 "Redundant override", doc 08
/// §8.1, FR-CON-025). It reads what [`WirePropsOf`] reads for one wire; it is no query (only the rule asks for it,
/// and only for a wire that carries an override).
pub fn wire_props_below_overrides(q: &Q, key: PotentialId, wire: &PhysicalWire) -> EffectiveProps {
    let ctx = Ctx {
        q,
        version: profile::resolve(&settings::profile_key(q)).0.version.clone(),
    };
    let mut bare = wire.clone();
    bare.overrides = Default::default();
    bare.override_sources = OverrideSources::default();
    ctx.props_of(&bare, key)
}

/// `wire_props(conn)`: a cold lookup into [`WirePropsOf`] of the connection's potential(s) (ARCH §6.3):
/// the wires the connection belongs to with their effective properties, in wire ID order. Empty for a
/// connection that forms no physical wire (bridges, bus lines, overview connections).
#[derive(Debug)]
pub struct ConnWireProps;

impl Query for ConnWireProps {
    type Key = Id<Connection>;
    type Value = Vec<(Id<Connection>, EffectiveProps)>;
    const FAMILY: &'static str = "wire_props";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Id<Connection>) -> Arc<Vec<(Id<Connection>, EffectiveProps)>> {
        let Some(conn) = q.connections().get(*key) else {
            return Arc::new(Vec::new());
        };
        let mut potentials: Vec<PotentialId> = [&conn.a, &conn.b]
            .into_iter()
            .filter_map(EndpointKey::of)
            .filter_map(|at| potential_id_at(q, at))
            .collect();
        potentials.sort();
        potentials.dedup();
        let mut out: BTreeMap<Id<Connection>, EffectiveProps> = BTreeMap::new();
        for p in potentials {
            let props = q.get::<WirePropsOf>(p);
            for w in props.by_connection.get(key).into_iter().flatten() {
                if let Some(e) = props.wires.get(w) {
                    out.entry(*w).or_insert_with(|| e.clone());
                }
            }
        }
        Arc::new(out.into_iter().collect())
    }
}

/// The scope of an [`EndClass`]: the functions of one device, or of every terminal of one strip.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EndScope {
    /// The functions of this device.
    Device(Id<Device>),
    /// The functions of every terminal of this strip.
    Strip(Id<Device>),
}

/// `end_class(scope)`: the highest circuit class (by rank: `Mains > Control > Analogue > Bus`; `Pe` and
/// unknown classes never rank) among the potentials that hold a CP of the scope's functions; `None` when none
/// ranks. It is the PE rule's read of a device or a strip (FR-CON-038), once per scope instead of once per wire
/// end. The class of a potential is its [`ProfileRowFor`] class. Policy Memo.
#[derive(Debug)]
pub struct EndClass;

impl Query for EndClass {
    type Key = EndScope;
    type Value = Option<CircuitClass>;
    const FAMILY: &'static str = "end_class";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, scope: &EndScope) -> Arc<Option<CircuitClass>> {
        let classes = potentials_of_functions(q, scope_functions(q, scope))
            .into_iter()
            .map(|p| {
                q.get_value_part::<ProfileRowFor>(ProfileKey::of_potential(q, p))
                    .class
                    .clone()
            });
        Arc::new(highest_ranked(classes))
    }
}

/// The functions of a scope: of its device, or of every terminal of its strip.
fn scope_functions(q: &Q, scope: &EndScope) -> Vec<Id<Function>> {
    let idx = q.idx();
    match scope {
        EndScope::Device(d) => idx.functions_of_device(*d).collect(),
        EndScope::Strip(s) => idx
            .terminals_of_strip(*s)
            .flat_map(|t| idx.functions_of_device(t))
            .collect(),
    }
}

/// `end_rating(scope)`: the highest rated current, with its device, among the devices that protect the potentials
/// holding a CP of the scope's functions; `None` when none has a rating. It is the PE rule's read of the rating at a
/// device or a strip, once per scope as [`EndClass`] is. Policy Memo.
#[derive(Debug)]
pub struct EndRating;

impl Query for EndRating {
    type Key = EndScope;
    type Value = Option<(ew_units::Dec3, Id<Device>)>;
    const FAMILY: &'static str = "end_rating";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, scope: &EndScope) -> Arc<Option<(ew_units::Dec3, Id<Device>)>> {
        let rated = potentials_of_functions(q, scope_functions(q, scope))
            .into_iter()
            .filter_map(|p| protection(q, p).map(|(device, current)| (current, device)))
            .max();
        Arc::new(rated)
    }
}

/// The device that protects the potential `id` (the flow's nearest upstream protective device, doc 08 §3.6) and its
/// rated current in A, where it has one with a rating.
fn protection(q: &Q, id: PotentialId) -> Option<(Id<Device>, ew_units::Dec3)> {
    let function = (*q.get::<crate::PotentialFlow>(id)).as_ref()?.protected_by?;
    let device = q.functions().get(function)?.device?;
    Some((device, crate::part_text::rated_current(q, device)?))
}

/// Whether the potential `id` is the return of circuits (N, M, L−), with the current of its type: an earth carries none
/// back.
fn return_current(q: &Q, id: PotentialId) -> Option<AcDc> {
    let ptype = attrs_of(q, id).ptype?;
    matches!(ptype, PotentialType::N | PotentialType::M | PotentialType::LMinus)
        .then(|| current_of(&ptype))
        .flatten()
}

/// The device that protects what feeds the load `load`, whose current the return `back` carries away, with its rated
/// current: the highest of the load's other potentials. One of the other current than the return's is of another circuit
/// (the 24 V DC control pins of a 400 V drive).
fn feeder_rating(q: &Q, load: Id<Function>, back: PotentialId) -> Option<(ew_units::Dec3, Id<Device>)> {
    let current = return_current(q, back)?;
    potentials_of_functions(q, [load])
        .into_iter()
        .filter(|p| *p != back)
        .filter(|p| {
            let fed = attrs_of(q, *p);
            let own = fed.ac_dc.or_else(|| current_of(fed.ptype.as_ref()?));
            !currents_differ(own.as_ref(), Some(&current))
        })
        .filter_map(|p| protection(q, p).map(|(device, rated)| (rated, device)))
        .max()
}

/// The largest feeder whose circuit a return carries back ([`ReturnRating`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Returned {
    /// The device that protects it.
    pub device: Id<Device>,
    /// Its rated current in A.
    pub current: ew_units::Dec3,
    /// Whether the return carries other circuits too: of other devices, or of a load whose feeder has no device that is
    /// known (a lamp on a PLC output). Their sum is not known here.
    pub several: bool,
}

/// `return_rating(potential)`: the largest feeder among the circuits that the return `potential` (N, M, L−) carries back
/// (doc 08 §4.2): the current of each flows in the return as in its feeder, so a load more keeps the size of its wires
/// or raises it. `None` for another potential and where no load stands behind a device that is known. Policy Memo.
#[derive(Debug)]
pub struct ReturnRating;

impl Query for ReturnRating {
    type Key = PotentialId;
    type Value = Option<Returned>;
    const FAMILY: &'static str = "return_rating";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PotentialId) -> Arc<Self::Value> {
        let flow = q.get::<crate::PotentialFlow>(*key);
        let loads = flow.as_ref().as_ref().map_or(&[][..], |f| &f.loads);
        let rated: Vec<_> = (loads.iter())
            .map(|l| feeder_rating(q, l.function, *key))
            .collect();
        let largest = rated.iter().flatten().max().copied();
        Arc::new(largest.map(|(current, device)| Returned {
            device,
            current,
            several: (rated.iter()).any(|r| r.is_none_or(|(_, other)| other != device)),
        }))
    }
}

/// The potentials holding a CP of `functions`, sorted and without duplicates.
fn potentials_of_functions(q: &Q, functions: impl IntoIterator<Item = Id<Function>>) -> Vec<PotentialId> {
    let mut potentials: Vec<PotentialId> = Vec::new();
    for f in functions {
        for cp in q.get::<FunctionCps>(f).iter() {
            if let Some(p) = potential_id_at(q, EndpointKey::Cp(f, cp.idx)) {
                potentials.push(p);
            }
        }
    }
    potentials.sort();
    potentials.dedup();
    potentials
}

/// The rating a wire's size must carry: for a wire of its class, its potential's protecting device and
/// rated current, else those of the largest feeder it returns ([`ReturnRating`]); for a PE wire, the highest rating at its
/// two ends (the potentials of each end's function and [`EndRating`] of its device or strip), as the PE rule reads the
/// class there. `None` without a rated device.
fn rating(
    q: &Q,
    wire: &PhysicalWire,
    key: PotentialId,
    rule: SizeRule,
) -> Option<(Id<Device>, ew_units::Dec3)> {
    match rule {
        SizeRule::Class => protection(q, key).or_else(|| {
            let returned = (*q.get_value_part::<ReturnRating>(key))?;
            Some((returned.device, returned.current))
        }),
        SizeRule::PeHighestAtEnds => wire
            .ends
            .iter()
            .filter(|e| e.kind == EndKind::Device)
            .flat_map(|e| {
                let own = potentials_of_functions(q, [e.cp.function])
                    .into_iter()
                    .filter_map(|p| protection(q, p).map(|(d, c)| (c, d)));
                let scope = q
                    .functions()
                    .get(e.cp.function)
                    .and_then(|f| f.device)
                    .and_then(|d| {
                        q.devices().get(d).map(|dev| match &dev.aspects.terminal {
                            Some(t) => EndScope::Strip(t.strip),
                            None => EndScope::Device(d),
                        })
                    });
                own.chain(scope.and_then(|s| *q.get_value_part::<EndRating>(s)))
                    .collect::<Vec<_>>()
            })
            .max()
            .map(|(c, d)| (d, c)),
        SizeRule::Bond | SizeRule::Rating { .. } => None,
    }
}

/// The protecting device of `wire` (a physical wire of the potential `key`) and its rated current, as the wire's size
/// reads them ([`rating`]: the potential's for a wire of its class, the highest at its ends for a PE wire); `None` for
/// a bond wire and without a rated device.
pub fn wire_rating(q: &Q, key: PotentialId, wire: &PhysicalWire) -> Option<(Id<Device>, ew_units::Dec3)> {
    if wire.bond.is_some() {
        return None;
    }
    let row = q.get_value_part::<ProfileRowFor>(ProfileKey::new(&attrs_of(q, key), own_class(q, key)));
    let rule = if row.class == CircuitClass::Pe {
        SizeRule::PeHighestAtEnds
    } else {
        SizeRule::Class
    };
    rating(q, wire, key, rule)
}

/// The rating a size that a person chose is held against, set by hand (EW-POT-022) or by a cable's core (EW-POT-024):
/// [`wire_rating`], but none for a return of several circuits, of which nothing says whose current this wire carries.
pub fn required_rating(q: &Q, key: PotentialId, wire: &PhysicalWire) -> Option<(Id<Device>, ew_units::Dec3)> {
    let shared = || q.get_value_part::<ReturnRating>(key).is_some_and(|r| r.several);
    wire_rating(q, key, wire).filter(|_| protection(q, key).is_some() || !shared())
}

/// The protective device at an end of the connection `conn` whose rating no size takes because no supply feeds its
/// potential (doc 08 §4.2): a function of a protective device (its FnDef's category) whose device has a rated current,
/// ending the connection on a potential the flow does not reach. Properties says so on the wire's Cross-section row;
/// `None` otherwise.
pub fn unfed_protection(q: &Q, conn: Id<Connection>) -> Option<Id<Device>> {
    let c = q.connections().get(conn)?;
    [&c.a, &c.b].into_iter().find_map(|end| {
        let at = EndpointKey::of(end)?;
        let EndpointKey::Cp(f, _) = at else {
            return None;
        };
        if !q.get::<crate::FunctionLinksOf>(f).protection {
            return None;
        }
        let device = q.functions().get(f)?.device?;
        crate::part_text::rated_current(q, device)?;
        let potential = potential_id_at(q, at)?;
        let reached = (*q.get::<crate::PotentialFlow>(potential))
            .as_ref()
            .is_some_and(|flow| flow.distance.is_some());
        (!reached).then_some(device)
    })
}

/// Why no protective device's rating sizes a wire (doc 08 §4.2): what its Cross-section row says beside a size of
/// the profile ([`unrated`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unrated {
    /// It ends on this protective device, whose potential no supply reaches ([`unfed_protection`]).
    UnfedProtection(Id<Device>),
    /// No supply reaches its potential.
    NoSupply,
    /// A supply reaches it, no protective device stands upstream, and it returns the circuit of none that is known.
    NoProtection,
}

/// Why no protective device's rating sizes the connection `conn` (doc 08 §4.2): a protective device at an end that no
/// supply feeds, else no supply reaching its potential, else no protective device upstream; `None` where a rating sizes
/// the wire ([`wire_rating`], a return's largest feeder too), and where the device upstream states none.
pub fn unrated(q: &Q, conn: Id<Connection>) -> Option<Unrated> {
    let c = q.connections().get(conn)?;
    let potential = [&c.a, &c.b]
        .into_iter()
        .filter_map(EndpointKey::of)
        .find_map(|at| potential_id_at(q, at))?;
    let wires = q.get::<PhysicalWiresOf>(potential);
    if (wires.wires.iter()).any(|w| w.constituents.contains(&conn) && wire_rating(q, potential, w).is_some())
    {
        return None;
    }
    if let Some(device) = unfed_protection(q, conn) {
        return Some(Unrated::UnfedProtection(device));
    }
    let flow = q.get::<crate::PotentialFlow>(potential);
    match (*flow).as_ref() {
        Some(f) if f.distance.is_some() => f.protected_by.is_none().then_some(Unrated::NoProtection),
        _ => Some(Unrated::NoSupply),
    }
}

/// The reads shared by the wires of one query.
struct Ctx<'a> {
    q: &'a Q,
    version: String,
}

/// The rank of a class in the PE rule: `Mains > Control > Analogue > Bus`; `Pe` and unknown classes have
/// none.
fn rank(class: &CircuitClass) -> Option<u8> {
    match class {
        CircuitClass::Mains => Some(3),
        CircuitClass::Control => Some(2),
        CircuitClass::Analogue => Some(1),
        CircuitClass::Bus => Some(0),
        _ => None,
    }
}

/// The highest class of `classes` by [`rank`]; `None` when none ranks.
fn highest_ranked(classes: impl IntoIterator<Item = CircuitClass>) -> Option<CircuitClass> {
    classes
        .into_iter()
        .filter_map(|c| rank(&c).map(|r| (r, c)))
        .max_by_key(|(r, _)| *r)
        .map(|(_, c)| c)
}

/// The highest class of `classes` by [`rank`]; `Control` when none ranks (FR-CON-038).
fn highest(classes: impl IntoIterator<Item = CircuitClass>) -> CircuitClass {
    highest_ranked(classes).unwrap_or(CircuitClass::Control)
}

/// `Some(Prov)` of a set value.
fn set<T: Clone>(value: &Option<T>, source: impl FnOnce() -> PropSource) -> Option<Prov<T>> {
    value.as_ref().map(|v| Prov::new(v.clone(), source()))
}

/// `Some(Prov(true))` of a flag that is on (an unset flag is not an override).
fn flag(on: bool, source: impl FnOnce() -> PropSource) -> Option<Prov<bool>> {
    on.then(|| Prov::new(true, source()))
}

/// Level 3: the first definition, in the order given, whose props set the member `get` reads.
fn from_defs<T>(
    defs: &[(Id<PotentialDef>, Arc<PotentialDef>)],
    get: impl Fn(&WireProps) -> Option<T>,
) -> Option<Prov<T>> {
    defs.iter()
        .find_map(|(d, r)| get(&r.props).map(|v| Prov::new(v, PropSource::PotentialDef(*d))))
}

/// The members one level sets, as candidates for [`pick`].
struct Level {
    csa: Option<Prov<Csa>>,
    colour: Option<Prov<ColourSpec>>,
    wire_part: Option<Prov<PartRef>>,
    insulation: Option<Prov<Ident>>,
    function: Option<Prov<Ident>>,
    shielded: Option<Prov<bool>>,
    twisted: Option<Prov<bool>>,
}

impl Ctx<'_> {
    /// The final attributes of a potential: the flow values, else the partition's own.
    fn attrs(&self, id: PotentialId) -> Attrs {
        attrs_of(self.q, id)
    }

    /// The profile row of an attribute set and an own class, read as a cut-off point.
    fn row(&self, attrs: &Attrs, class: Option<CircuitClass>) -> Arc<ProfileRow> {
        self.q
            .get_value_part::<ProfileRowFor>(ProfileKey::new(attrs, class))
    }

    /// The circuit class of a potential: its definition's, else the size profile's class rules (the built-in
    /// rules without a profile).
    fn class_of(&self, id: PotentialId, attrs: &Attrs) -> CircuitClass {
        self.row(attrs, own_class(self.q, id)).class.clone()
    }

    /// The classes at one wire end (the PE rule): the potentials of the end's own function, and the
    /// [`EndClass`] of its device or strip.
    ///
    /// Today's rule takes the classes of the potentials of the union of the end's function, the functions of
    /// its device (or of every terminal of its strip), and picks the highest by [`rank`]. [`EndClass`] of the
    /// scope is the highest ranked class of the scope's part of that union, so the highest of
    /// `own function's classes ∪ {EndClass}` is the highest of the union: the maximum of a union is the
    /// maximum of the maxima of its parts, and [`rank`] is injective on the ranked classes, so the class with
    /// the maximum rank is unique and does not depend on how the union is split.
    fn end_classes(&self, end: &WireEnd) -> Vec<CircuitClass> {
        if end.kind != EndKind::Device {
            return Vec::new();
        }
        let f = end.cp.function;
        let Some(function) = self.q.functions().get(f) else {
            return Vec::new();
        };
        let mut classes: Vec<CircuitClass> = potentials_of_functions(self.q, [f])
            .into_iter()
            .map(|p| self.class_of(p, &self.attrs(p)))
            .collect();
        let device = function
            .device
            .and_then(|d| self.q.devices().get(d).map(|dev| (d, dev)));
        let scope = device.map(|(d, dev)| match &dev.aspects.terminal {
            Some(t) => EndScope::Strip(t.strip),
            None => EndScope::Device(d),
        });
        if let Some(scope) = scope {
            classes.extend(self.q.get_value_part::<EndClass>(scope).as_ref().clone());
        }
        classes
    }

    /// The class of a PE wire: the highest class at its two ends.
    fn highest_at_ends(&self, wire: &PhysicalWire) -> CircuitClass {
        highest(wire.ends.iter().flat_map(|e| self.end_classes(e)))
    }

    /// The effective properties of one wire of the potential `key`.
    fn props_of(&self, wire: &PhysicalWire, key: PotentialId) -> EffectiveProps {
        let q = self.q;
        let bond = wire.bond.is_some();
        // The potentials levels 3 and 2 read: the key potential, or both of a bond wire.
        let pots: Vec<PotentialId> = if bond { wire.potentials.clone() } else { vec![key] };

        // Level 7: the merged overrides, each naming the constituent that carries it.
        let o = &wire.overrides;
        let s = &wire.override_sources;
        let src7 = |from: Option<Id<Connection>>| move || PropSource::Override(from.unwrap_or(wire.id));
        let l7 = Level {
            csa: set(&o.csa, src7(s.csa)),
            colour: set(&o.colour, src7(s.colour)),
            wire_part: set(&o.wire_part, src7(s.wire_part)),
            insulation: set(&o.insulation, src7(s.insulation)),
            function: set(&o.function, src7(s.function)),
            shielded: flag(o.flags.shielded, src7(s.shielded)),
            twisted: flag(o.flags.twisted, src7(s.twisted)),
        };

        // Level 6: the conductor of a core.
        let conductor = wire.core.and_then(|c| q.conductors().get(c).map(|r| (c, r)));
        let l6_csa = conductor.and_then(|(c, r)| set(&r.csa, || PropSource::Conductor(c)));
        let l6_colour = conductor.and_then(|(c, r)| set(&r.colour, || PropSource::Conductor(c)));

        // Level 3: per member, the first definition in ID order that sets it.
        let defs: Vec<(Id<PotentialDef>, Arc<PotentialDef>)> = pots
            .iter()
            .flat_map(|p| {
                potential_part(q, *p)
                    .get(*p)
                    .map(|p| p.defs.clone())
                    .unwrap_or_default()
            })
            .filter_map(|d| q.potential_defs().get(d).map(|r| (d, r.clone())))
            .collect();
        // A merged 0 V/PE potential (a PE definition whose type does not apply) takes the PE colour.
        let pe_defs: Vec<(Id<PotentialDef>, Arc<PotentialDef>)> = defs
            .iter()
            .filter(|(_, d)| d.ptype == Some(PotentialType::Pe))
            .cloned()
            .collect();
        let pe_merged = !bond
            && !pe_defs.is_empty()
            && !matches!(
                self.attrs(key).ptype,
                Some(PotentialType::Pe | PotentialType::Pen)
            );
        let l3 = Level {
            csa: from_defs(&defs, |p| p.csa.clone()),
            colour: from_defs(if pe_merged { &pe_defs } else { &defs }, |p| p.colour.clone()),
            wire_part: from_defs(&defs, |p| p.wire_part.clone()),
            insulation: from_defs(&defs, |p| p.insulation.clone()),
            function: from_defs(&defs, |p| p.function.clone()),
            shielded: from_defs(&defs, |p| p.flags.shielded.then_some(true)),
            twisted: from_defs(&defs, |p| p.flags.twisted.then_some(true)),
        };

        // Level 2: the colour row and the size row, and level 0 from the same attributes.
        let pe = Attrs {
            ptype: Some(PotentialType::Pe),
            ..Attrs::default()
        };
        let (size_attrs, colour_row, class, rule) = if bond {
            let colour_row = self.row(&pe, None);
            let non_pe = wire
                .potentials
                .iter()
                .map(|p| (*p, self.attrs(*p)))
                .find(|(_, a)| a.ptype != Some(PotentialType::Pe));
            let class = non_pe.map_or(CircuitClass::Control, |(p, a)| self.class_of(p, &a));
            (pe.clone(), colour_row, class, SizeRule::Bond)
        } else {
            let attrs = self.attrs(key);
            let row = self.row(&attrs, own_class(q, key));
            let (class, rule) = if row.class == CircuitClass::Pe {
                (self.highest_at_ends(wire), SizeRule::PeHighestAtEnds)
            } else {
                (row.class.clone(), SizeRule::Class)
            };
            // The colour row of a PE potential; the class and the size row keep the applied type.
            let colour_row = if pe_merged { self.row(&pe, None) } else { row };
            (attrs, colour_row, class, rule)
        };
        let colour_attrs = if bond || pe_merged { pe } else { size_attrs.clone() };
        let colour2 = match (&colour_row.colour, wire.core) {
            (Some((profile, row, c)), None) => Some(Prov::new(
                c.clone(),
                PropSource::ColourRow {
                    profile: profile.clone(),
                    row: *row,
                },
            )),
            _ => None,
        };
        // The size row of the final class (the key of the potential's own row when the class is its own).
        let size_row = self.row(&size_attrs, Some(class.clone()));
        let csa2 = size_row.csa.as_ref().map(|(profile, csa)| {
            Prov::new(
                csa.clone(),
                PropSource::SizeRow {
                    profile: profile.clone(),
                    class: class.clone(),
                    rule,
                },
            )
        });

        // Level 0: the built-ins of the derivation profile.
        let built_in = || PropSource::BuiltIn {
            profile: self.version.clone(),
        };
        let csa0 = Some(Prov::new(builtin_csa(&class), built_in()));
        let colour0 = Some(Prov::new(builtin_colour_for(&colour_attrs, &class), built_in()));
        // Below level 3, a wire whose protecting device is rated above what that size carries by the current table
        // (a PE wire: the highest rating at its ends; no bond wire) takes the table's least size that carries it; a
        // size below the table stays (doc 08 §4.2).
        let below = pick([csa2, csa0]);
        // A size row in AWG or kcmil by its area, as one in mm² (FT-2549).
        let size = below.as_ref().and_then(|p| p.value.area_mm2());
        let raised = size.and_then(|size| {
            let (device, current) = rating(q, wire, key, rule)?;
            let (table, csa) = csa_raised(size, current)?;
            Some(Prov::new(
                csa,
                PropSource::SizeRow {
                    profile: table.to_owned(),
                    class: class.clone(),
                    rule: SizeRule::Rating {
                        device,
                        current,
                        returns: (rule == SizeRule::Class && protection(q, key).is_none())
                            .then(|| (*q.get_value_part::<ReturnRating>(key)).map(|r| r.several))
                            .flatten(),
                    },
                },
            ))
        });
        let below = raised.or(below);

        // A cable's shield has the size and the colour its conductor states (a person's own override aside), none
        // that a rule, a default or the built-ins would give a core (doc 08 §7.4).
        let shield = conductor.is_some_and(|(_, r)| r.shield);
        let (csa, colour) = if shield {
            (pick([l6_csa, l7.csa]), pick([l6_colour, l7.colour]))
        } else {
            (
                pick([l6_csa, l7.csa, l3.csa, below]),
                pick([l6_colour, l7.colour, l3.colour, colour2, colour0]),
            )
        };
        EffectiveProps {
            csa,
            colour,
            wire_part: pick([l7.wire_part, l3.wire_part]),
            insulation: pick([l7.insulation, l3.insulation]),
            function: pick([l7.function, l3.function]),
            shielded: pick([l7.shielded, l3.shielded]),
            twisted: pick([l7.twisted, l3.twisted]),
            class: Some(class),
        }
    }
}

/// The part a wire is cut from (doc 07 §2.5 "The parts a wire consumes"): the one its chain names (`props.wire_part`:
/// the wire, its potential's definition), else the first wire part of the workshop stock
/// (`ProjectSettings.workshop.stock`, in its order) whose wire section gives the wire's cross-section, in mm² or a
/// gauge's standard area ([`Csa::area_mm2`]), and its colour, else none. The wire's size and colour come from its rules, never from its part.
pub fn wire_part_of(q: &Q, props: &EffectiveProps) -> Option<PartRef> {
    if let Some(p) = &props.wire_part {
        return Some(p.value.clone());
    }
    let csa = props.csa.as_ref().and_then(|p| p.value.area_mm2())?;
    let colour = props.colour.as_ref().map(|p| &p.value);
    let parts = q.parts();
    q.project()
        .settings
        .workshop
        .stock
        .iter()
        .find(|r| {
            parts.get(r.copy).is_some_and(|c| {
                c.item.kind == ew_schema::PartKind::Wire
                    && c.item
                        .sections
                        .wire
                        .as_ref()
                        .is_some_and(|w| Csa::same_area(w.csa, csa) && w.colour.as_ref() == colour)
            })
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_class_ranks_mains_over_control_over_analogue_over_bus() {
        use CircuitClass::*;
        assert_eq!(highest([Bus, Analogue]), Analogue);
        assert_eq!(highest([Analogue, Control, Bus]), Control);
        assert_eq!(highest([Control, Mains, Pe]), Mains);
        // Pe is ignored, and no class at all is Control.
        assert_eq!(highest([Pe]), Control);
        assert_eq!(highest([]), Control);
    }

    #[test]
    fn levels_are_ordered_by_precedence() {
        let levels = [
            PropSource::ColourRow {
                profile: "p".into(),
                row: 0,
            },
            PropSource::BuiltIn { profile: "v".into() },
        ];
        assert_eq!(levels.clone().map(|s| s.level()), [2, 0]);
        let top = pick([
            None,
            Some(Prov::new(1, levels[0].clone())),
            Some(Prov::new(2, levels[1].clone())),
        ]);
        assert_eq!(top.map(|p| p.value), Some(1));
    }
}
