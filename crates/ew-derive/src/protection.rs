// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What protects a wire (doc 08 §4.2.1), the one answer that the sizes, the rows of Properties, the lists, the notice and
//! the check ask: [`protected`]. It is the protective device directly before it; else the largest feeder that is known
//! behind the boxes it hangs on; else what its supply states of itself. What the project's supply is stands here too
//! ([`ProjectSupply`], [`drawn_supply`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{
    AcDc, CircuitClass, Connection, Device, ExternalRef, Function, FunctionKind, PotentialType, SupplySpec,
};
use ew_units::Dec3;

use crate::flow::{Feeder, PotentialFlow, final_type};
use crate::part_text::{output_current, rated_current};
use crate::potentials::{PotentialId, PotentialPartition, potential_part};
use crate::query::{Policy, Query};
use crate::supply::{
    current_of, currents_differ, first_drawn_at, is_earth, is_return, is_supply_mark, own_supplies, role_at,
    source_outputs, supply_device, supply_marks,
};
use crate::wire_profile::{ProfileKey, ProfileRowFor, attrs_of, own_class};
use crate::wire_props::potentials_of_functions;
use crate::xref::external_text;
use crate::{DeviceTag, Q, output_at, supply_origin};

/// A supply: what a potential takes its current from before any protective device. Each states its own protection in one
/// place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Supply {
    /// The project's ([`ProjectSupply`]): its upstream rating.
    Project,
    /// Any other infeed: it states nothing, the drawing does, by a protective device behind it.
    Mark(Id<Function>),
    /// A device with a pin that gives a voltage: its output current.
    Device(Id<Device>),
}

impl Supply {
    /// Where it stands, as it prints: the place it comes from, or the device's tag; empty where it names none.
    pub fn place(&self, q: &Q) -> String {
        match self {
            Supply::Project => home_text(q),
            Supply::Mark(f) => supply_origin(q, *f),
            Supply::Device(d) => tag(q, *d),
        }
    }
}

/// What protects a potential.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Protector {
    /// A protective device of the project.
    Device(Id<Device>),
    /// The supply, which states its own protection.
    Supply(Supply),
}

impl Protector {
    /// Its name within a sentence: the device's tag, or the supply by where it stands.
    pub fn words(&self, q: &Q) -> TextArg {
        match self {
            Protector::Device(d) => tag(q, *d).into(),
            Protector::Supply(s) => match s.place(q) {
                place if place.is_empty() => text!("protector-supply-unnamed").into(),
                place => text!("protector-supply", place).into(),
            },
        }
    }
}

fn tag(q: &Q, device: Id<Device>) -> String {
    let tag = q.get::<DeviceTag>(device).as_ref().as_ref().map(|t| t.short());
    tag.unwrap_or_else(|| "?".to_owned())
}

/// How a rating comes to a wire.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Reach {
    /// The wire stands behind the protection.
    Behind,
    /// It stands behind a device whose inside is not known, and that behind the protection: its largest feeder.
    Through,
    /// It returns the one circuit of the protection.
    Return,
    /// It returns several circuits, the protection's the largest whose rating is known. Their sum is not known here.
    Returns,
}

/// The rating a potential's wires stand under. The greater of two is the one of the larger current.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Protection {
    /// The rated current in A.
    pub current: Dec3,
    /// What has it.
    pub by: Protector,
    /// How it comes to the wire.
    pub reach: Reach,
}

/// What protects the wires of a potential ([`protected`]).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Protected {
    /// What protects them, its rating stated or not.
    pub by: Option<Protector>,
    /// The largest rating that is known: what their size reads.
    pub rating: Option<Protection>,
    /// The supplies that reach them before any protective device, each with the current it states of its protection.
    pub supplies: Vec<(Supply, Option<Dec3>)>,
    /// The protective devices they stand behind, directly or over a box, that state no rated current.
    pub unrated: Vec<Id<Device>>,
}

impl Protected {
    /// The supplies that state nothing.
    pub fn open(&self) -> impl Iterator<Item = Supply> + '_ {
        (self.supplies.iter()).filter_map(|(s, stated)| stated.is_none().then_some(*s))
    }

    /// The largest protection the supplies state, coming to the wire by `reach`.
    pub(crate) fn stated(&self, reach: Reach) -> Option<Protection> {
        let stated = self.supplies.iter().filter_map(|(s, current)| {
            Some(Protection {
                current: (*current)?,
                by: Protector::Supply(*s),
                reach,
            })
        });
        stated.max()
    }
}

/// What protects the wires of the potential `p` (doc 08 §4.2.1): the protective device before it, no box between; else
/// the largest of its feeders whose rating is known, at any depth; else what the supplies that reach it state. A return has
/// the rating of its own protective device or none here: its size is that of what it returns ([`crate::ReturnRating`]),
/// else what its supplies state. An earth has no answer.
pub fn protected(q: &Q, p: PotentialId) -> Protected {
    let entry = q.get::<PotentialFlow>(p);
    let Some(entry) = entry.as_ref().as_ref() else {
        return Protected::default();
    };
    let of_type = |is: fn(&PotentialType) -> bool| entry.ptype.as_ref().is_some_and(|t| is(&t.value));
    if of_type(is_earth) {
        return Protected::default();
    }
    let device = |f: Id<Function>| q.functions().get(f).and_then(|f| f.device);
    let rated = |d: Id<Device>, reach| {
        Some(Protection {
            current: rated_current(q, d)?,
            by: Protector::Device(d),
            reach,
        })
    };
    if let Some(d) = entry.protected_by.map(device) {
        return Protected {
            by: d.map(Protector::Device),
            rating: d.and_then(|d| rated(d, Reach::Behind)),
            supplies: Vec::new(),
            unrated: d.filter(|d| rated_current(q, *d).is_none()).into_iter().collect(),
        };
    }
    let mut out = Protected::default();
    if entry.distance.is_some() {
        out.supplies = supplies_of(q, p);
        if !of_type(is_return) {
            out.rating = out.stated(Reach::Behind);
            out.by = out.rating.map(|r| r.by);
        }
        return out;
    }
    if !takes_current(q, p) {
        return out;
    }
    let mut devices: Vec<(Id<Function>, Id<Device>)> = Vec::new();
    for feeder in &entry.feeders {
        match feeder {
            Feeder::Protected(f) => devices.extend(device(*f).map(|d| (*f, d))),
            Feeder::Open(u) => out.supplies.extend(supplies_of(q, *u)),
        }
    }
    out.supplies.sort();
    out.supplies.dedup();
    let silent: BTreeSet<_> = (devices.iter().map(|(_, d)| *d))
        .filter(|d| rated_current(q, *d).is_none())
        .collect();
    out.unrated = silent.into_iter().collect();
    let known = devices.iter().filter_map(|(_, d)| rated(*d, Reach::Through));
    out.rating = known.chain(out.stated(Reach::Through)).max();
    let first = || devices.iter().min_by_key(|(f, _)| (first_drawn_at(q, *f), *f));
    out.by = (out.rating.map(|r| r.by)).or_else(|| first().map(|(_, d)| Protector::Device(*d)));
    out
}

/// Whether a wire of the potential `p` is the live conductor of a mains or a control circuit: a return, an earth, a bus and
/// an analogue value are not.
pub fn takes_current(q: &Q, p: PotentialId) -> bool {
    if final_type(q, p).is_some_and(|t| is_return(&t)) {
        return false;
    }
    let row = q.get_value_part::<ProfileRowFor>(ProfileKey::new(&attrs_of(q, p), own_class(q, p)));
    matches!(row.class, CircuitClass::Mains | CircuitClass::Control)
}

/// Whether `device` has a protective function (`FunctionLinksOf::protection`).
pub fn is_protective_device(q: &Q, device: Id<Device>) -> bool {
    q.idx()
        .functions_of_device(device)
        .any(|f| q.get::<crate::FunctionLinksOf>(f).protection)
}

/// Whether a supply reaches the potential `p`, by itself or over a device whose inside is not known.
pub(crate) fn is_fed(q: &Q, p: PotentialId) -> bool {
    let entry = q.get::<PotentialFlow>(p);
    (entry.as_ref().as_ref())
        .is_some_and(|e| e.distance.is_some() || !e.feeders.is_empty() && takes_current(q, p))
}

/// The supplies at the root of the potential `p`, which one reaches before any protective device, with what each states.
fn supplies_of(q: &Q, p: PotentialId) -> Vec<(Supply, Option<Dec3>)> {
    let mut root = p;
    while let Some(up) = (q.get::<PotentialFlow>(root).as_ref().as_ref()).and_then(|e| e.upstream) {
        root = up.from;
    }
    let project = q.get_value_part::<ProjectSupply>(());
    let marks = supply_marks(q, root).into_iter().map(|mark| {
        let of_project = supply_origin(q, mark) == home_text(q)
            && !currents_differ(carried(q, root).as_ref(), project.current.as_ref());
        if of_project {
            (Supply::Project, project.upstream_rating)
        } else {
            (Supply::Mark(mark), None)
        }
    });
    let part = potential_part(q, root);
    let outputs = part.get(root).map(|p| source_outputs(q, p)).unwrap_or_default();
    let devices = (outputs.into_iter())
        .filter_map(|cp| supply_device(q, cp))
        .map(|d| (Supply::Device(d), output_current(q, d)));
    let mut supplies: Vec<_> = marks.chain(devices).collect();
    supplies.sort();
    supplies.dedup();
    supplies
}

/// AC or DC on the potential `p`, as it says or as its type is.
fn carried(q: &Q, p: PotentialId) -> Option<AcDc> {
    let attrs = attrs_of(q, p);
    attrs.ac_dc.or_else(|| current_of(attrs.ptype.as_ref()?))
}

/// A protective device whose rating a change raised ([`raised_ratings`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Raised {
    /// The device.
    pub device: Id<Device>,
    /// Its rated current now, in A.
    pub current: Dec3,
    /// The wires before it that are too thin for that rating and that nothing the project knows protects.
    pub wires: BTreeSet<Id<Connection>>,
}

/// The protective devices whose rated current is higher in `after` than in `before`, each with the wires before it that
/// stayed behind; a device without such a wire is left out.
pub fn raised_ratings(before: &Q, after: &Q) -> Vec<Raised> {
    let part = after.get::<PotentialPartition>(());
    let mut raised: BTreeMap<Id<Device>, Raised> = BTreeMap::new();
    for (f, _) in part.functions().filter(|(_, links)| links.protection) {
        let Some(device) = after.functions().get(f).and_then(|x| x.device) else {
            continue;
        };
        let (Some(was), Some(current)) = (rated_current(before, device), rated_current(after, device)) else {
            continue;
        };
        if was >= current {
            continue;
        }
        let of = raised.entry(device).or_insert_with(|| Raised {
            device,
            current,
            wires: BTreeSet::new(),
        });
        for p in potentials_of_functions(after, [f]) {
            let unprotected = |p: &PotentialId| {
                let by = protected(after, *p);
                by.by.is_none() && by.open().next().is_some() && takes_current(after, *p)
            };
            let mut at = Some(p).filter(unprotected);
            while let Some(p) = at {
                let props = after.get::<crate::WirePropsOf>(p);
                let thin = props.wires.iter().filter(|(_, w)| {
                    let size = w.csa.as_ref().and_then(|c| c.value.area_mm2());
                    size.is_some_and(|s| crate::csa_short_of(s, current).is_some())
                });
                of.wires.extend(thin.map(|(id, _)| *id));
                let entry = after.get::<PotentialFlow>(p);
                at = entry
                    .as_ref()
                    .as_ref()
                    .and_then(|e| Some(e.upstream.as_ref()?.from));
            }
        }
    }
    raised.into_values().filter(|r| !r.wires.is_empty()).collect()
}

/// The value of [`ProjectSupply`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatedSupply {
    /// Where it comes from: its origin, else that of the first infeed in the order of the drawing that names one; `None`
    /// where neither does.
    pub home: Option<Id<ExternalRef>>,
    /// AC or DC: what the project states where an infeed from there carries it, or where none carries a known one; else
    /// that of the first infeed drawn from there. `None` where neither says.
    pub current: Option<AcDc>,
    /// The rated current of the protection before it, in A.
    pub upstream_rating: Option<Dec3>,
}

/// `project_supply()`: what the project says of the supply that comes in ([`StatedSupply`]). Policy Memo: its readers do
/// not follow the other edits of the project record.
#[derive(Debug)]
pub struct ProjectSupply;

impl Query for ProjectSupply {
    type Key = ();
    type Value = StatedSupply;
    const FAMILY: &'static str = "project_supply";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<StatedSupply> {
        let supply = q.project().supply.as_ref();
        let origin = supply.and_then(|s| s.origin.as_ref());
        let marks = marks_drawn(q);
        let named = || {
            let first = marks.iter().find(|f| !supply_origin(q, **f).is_empty())?;
            match &q.functions().get(*first)?.kind {
                FunctionKind::Ip(ip) => ip.external,
                _ => None,
            }
        };
        let home = origin.and_then(|o| o.source).or_else(named);
        let carried: Vec<AcDc> = (infeeds_from(q, &marks, home).into_iter())
            .filter_map(|p| carried(q, p))
            .collect();
        let stated = supply.map(|s| {
            if s.frequency == Dec3::ZERO {
                AcDc::Dc
            } else {
                AcDc::Ac
            }
        });
        let holds = |s: &AcDc| carried.is_empty() || carried.contains(s);
        Arc::new(StatedSupply {
            home,
            current: stated.filter(holds).or_else(|| carried.first().cloned()),
            upstream_rating: origin.and_then(|o| o.upstream_rating),
        })
    }
}

/// Where the project's supply comes from, as it prints; empty where nothing says it.
fn home_text(q: &Q) -> String {
    let home = q.get_value_part::<ProjectSupply>(()).home;
    home.map_or_else(String::new, |x| external_text(q, x))
}

/// The infeeds of the project in the order of the drawing.
fn marks_drawn(q: &Q) -> Vec<Id<Function>> {
    let functions = q.functions().iter().map(|(f, _)| f);
    let mut marks: Vec<Id<Function>> = functions.filter(|f| is_supply_mark(q, *f)).collect();
    marks.sort_by_cached_key(|f| (first_drawn_at(q, *f), *f));
    marks
}

/// The potentials that those of `marks` from `home` come in on, in their order.
fn infeeds_from(q: &Q, marks: &[Id<Function>], home: Option<Id<ExternalRef>>) -> Vec<PotentialId> {
    let home = home.map_or_else(String::new, |x| external_text(q, x));
    let from = marks.iter().filter(|m| supply_origin(q, **m) == home);
    from.flat_map(|m| potentials_of_functions(q, [*m])).collect()
}

/// The supply that is drawn, which the project's settings start from (doc 08 §4.2.1): of the infeeds from where the
/// project's supply comes, or where none is drawn of the first device that gives a voltage and has no input (a battery),
/// the highest voltage with its AC or DC, three phases where L1, L2 and L3 are drawn, N and PE as drawn. One phase, N, PE,
/// 230 V and 50 Hz where nothing is.
pub fn drawn_supply(q: &Q) -> SupplySpec {
    type Conductor = (Option<PotentialType>, Option<Dec3>, Option<AcDc>);
    let marks = marks_drawn(q);
    let conductors: Vec<Conductor> = if marks.is_empty() {
        let outputs = own_supplies(q).into_iter().next().unwrap_or_default();
        let given = outputs.into_iter().map(|cp| {
            let gives = output_at(q, cp);
            let voltage = gives.as_ref().filter(|o| !o.returns).map(|o| o.voltage);
            (role_at(q, cp), voltage, gives.and_then(|o| o.ac_dc))
        });
        given.collect()
    } else {
        let infeeds = infeeds_from(q, &marks, q.get_value_part::<ProjectSupply>(()).home);
        let comes_in = infeeds.into_iter().map(|p| {
            let attrs = attrs_of(q, p);
            (attrs.ptype, attrs.voltage, carried(q, p))
        });
        comes_in.collect()
    };
    let has = |t: PotentialType| conductors.iter().any(|(c, ..)| *c == Some(t.clone()));
    let highest = (conductors.iter())
        .filter(|(_, v, _)| v.is_some_and(|v| v > Dec3::ZERO))
        .rev()
        .max_by_key(|(_, v, _)| *v);
    let current = (highest.and_then(|c| c.2.clone())).or_else(|| conductors.iter().find_map(|c| c.2.clone()));
    let nothing = conductors.is_empty();
    SupplySpec {
        phases: if [PotentialType::L1, PotentialType::L2, PotentialType::L3]
            .into_iter()
            .all(has)
        {
            3
        } else {
            1
        },
        neutral: nothing || has(PotentialType::N),
        pe: nothing || has(PotentialType::Pe) || has(PotentialType::Pen),
        earthing: None,
        u_nom: highest.and_then(|c| c.1).unwrap_or(Dec3(230_000)),
        frequency: if current == Some(AcDc::Dc) {
            Dec3::ZERO
        } else {
            Dec3(50_000)
        },
        origin: None,
        extra: Default::default(),
    }
}
