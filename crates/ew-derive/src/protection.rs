// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What protects a potential (doc 08 §4.2), the one answer that the sizes of its wires, the rows of Properties, the
//! lists and the check ask: [`protector`] names it and [`protection`] gives its rated current. It is the nearest
//! protective device upstream by the flow; else, behind a device whose inside is not known, the largest feeder of that
//! device; else, before the first protective device, what the project's supply states of its own protection.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{AcDc, CircuitClass, Connection, Device, ExternalRef, Function, FunctionKind, PotentialType};
use ew_units::Dec3;

use crate::flow::{Feeder, PotentialFlow};
use crate::potentials::{PotentialId, PotentialPartition};
use crate::query::{Policy, Query};
use crate::supply::{
    current_of, currents_differ, first_drawn_at, is_earth, is_return, is_supply_mark, supply_marks,
};
use crate::wire_profile::{ProfileKey, ProfileRowFor, attrs_of, own_class};
use crate::xref::external_text;
use crate::{DeviceTag, Q, supply_origin};

/// What protects a potential.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Protector {
    /// A protective device of the project.
    Device(Id<Device>),
    /// The protection before the project's supply, whose rating the project states ([`ProjectSupply`]).
    Supply,
}

impl Protector {
    /// Its name within a sentence: the device's tag, or the supply by where it comes from.
    pub fn words(&self, q: &Q) -> TextArg {
        match self {
            Protector::Device(d) => {
                let tag = q.get::<DeviceTag>(*d).as_ref().as_ref().map(|t| t.short());
                tag.unwrap_or_else(|| "?".to_owned()).into()
            }
            Protector::Supply => match q.get_value_part::<ProjectSupply>(()).home {
                None => text!("protector-supply-unnamed").into(),
                Some(x) => text!("protector-supply", external_text(q, x)).into(),
            },
        }
    }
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

/// The rating of the protective device whose function is `f`.
fn device_protection(q: &Q, f: Id<Function>, reach: Reach) -> Option<Protection> {
    let device = q.functions().get(f)?.device?;
    Some(Protection {
        current: crate::part_text::rated_current(q, device)?,
        by: Protector::Device(device),
        reach,
    })
}

/// What protects the potential `p`, with its rating; `None` where nothing the project knows does, or where what does
/// states no rating. A return is protected by its own device alone here: its size is that of what it returns
/// ([`crate::ReturnRating`]).
pub fn protection(q: &Q, p: PotentialId) -> Option<Protection> {
    let entry = q.get::<PotentialFlow>(p);
    let entry = entry.as_ref().as_ref()?;
    if let Some(f) = entry.protected_by {
        return device_protection(q, f, Reach::Behind);
    }
    if entry.ptype.as_ref().is_some_and(|t| is_return(&t.value)) {
        return None;
    }
    if entry.distance.is_some() {
        return supply_protection(q, p);
    }
    let feeders = entry.feeders.iter().filter_map(|feeder| match feeder {
        Feeder::Protected(f) => device_protection(q, *f, Reach::Through),
        Feeder::Open(u) => supply_protection(q, *u).map(|s| Protection {
            reach: Reach::Through,
            ..s
        }),
    });
    feeders.max().filter(|_| takes_feeder(q, p))
}

/// Whether a wire of the potential `p` can be the circuit of a feeder: a bus and an analogue value are not.
fn takes_feeder(q: &Q, p: PotentialId) -> bool {
    let row = q.get_value_part::<ProfileRowFor>(ProfileKey::new(&attrs_of(q, p), own_class(q, p)));
    matches!(row.class, CircuitClass::Mains | CircuitClass::Control)
}

/// What protects the potential `p`, its rating stated or not.
pub fn protector(q: &Q, p: PotentialId) -> Option<Protector> {
    let nearest = q
        .get::<PotentialFlow>(p)
        .as_ref()
        .as_ref()
        .and_then(|e| e.protected_by);
    nearest
        .and_then(|f| q.functions().get(f)?.device)
        .map(Protector::Device)
        .or_else(|| protection(q, p).map(|x| x.by))
}

/// The protection that the project's supply states of itself, for a potential it reaches before any protective device; none
/// for an earth. It holds for the infeeds that come from where the project's supply does and carry its current, AC or DC
/// ([`ProjectSupply`]).
pub(crate) fn supply_protection(q: &Q, p: PotentialId) -> Option<Protection> {
    let current = q.get_value_part::<ProjectSupply>(()).upstream_rating?;
    let ours = (open_infeeds(q, p).into_iter()).any(|(root, mark)| of_project_supply(q, root, mark));
    ours.then_some(Protection {
        current,
        by: Protector::Supply,
        reach: Reach::Behind,
    })
}

/// Whether the infeed `mark` on the potential `root` is the project's supply, whose upstream rating holds for it.
fn of_project_supply(q: &Q, root: PotentialId, mark: Id<Function>) -> bool {
    let supply = q.get_value_part::<ProjectSupply>(());
    let attrs = attrs_of(q, root);
    let carried = attrs.ac_dc.or_else(|| current_of(attrs.ptype.as_ref()?));
    let home = supply.home.map_or_else(String::new, |x| external_text(q, x));
    !currents_differ(carried.as_ref(), Some(&supply.current)) && supply_origin(q, mark) == home
}

/// An infeed whose wires nothing the project knows protects ([`unprotected_from`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpenInfeed {
    /// The infeed.
    pub mark: Id<Function>,
    /// Whether it is the project's supply, so that its upstream rating would answer.
    pub of_project: bool,
}

/// The infeeds that a potential takes its current from with nothing the project knows protecting its wires: it stands
/// before the first protective device, or behind a device whose inside is not known and that itself stands there. Empty
/// where something protects it ([`protector`]) and for a return, whose size is that of what it returns.
pub fn unprotected_from(q: &Q, p: PotentialId) -> Vec<OpenInfeed> {
    let entry = q.get::<PotentialFlow>(p);
    let Some(entry) = entry.as_ref().as_ref() else {
        return Vec::new();
    };
    if protector(q, p).is_some() || entry.ptype.as_ref().is_some_and(|t| is_return(&t.value)) {
        return Vec::new();
    }
    let mut from: Vec<PotentialId> = Vec::new();
    if entry.distance.is_some() {
        from.push(p);
    } else if takes_feeder(q, p) {
        for feeder in &entry.feeders {
            match feeder {
                Feeder::Open(u) => from.push(*u),
                Feeder::Protected(_) => return Vec::new(),
            }
        }
    }
    (from.into_iter().flat_map(|u| open_infeeds(q, u)))
        .map(|(root, mark)| OpenInfeed {
            mark,
            of_project: of_project_supply(q, root, mark),
        })
        .collect()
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
        let rated = |q: &Q| crate::part_text::rated_current(q, device);
        let (Some(was), Some(current)) = (rated(before), rated(after)) else {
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
        for p in crate::wire_props::potentials_of_functions(after, [f]) {
            let mut at = Some(p).filter(|p| !unprotected_from(after, *p).is_empty());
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

/// The infeeds that reach the potential `p` before any protective device, each with the potential it comes in on; none for
/// an earth.
fn open_infeeds(q: &Q, p: PotentialId) -> Vec<(PotentialId, Id<Function>)> {
    let mut root = p;
    loop {
        let entry = q.get::<PotentialFlow>(root);
        let Some(entry) = entry.as_ref().as_ref() else {
            return Vec::new();
        };
        let earth = |t: &crate::potentials::Attr<PotentialType>| is_earth(&t.value);
        if entry.distance.is_none() || entry.protected_by.is_some() || entry.ptype.as_ref().is_some_and(earth)
        {
            return Vec::new();
        }
        match entry.upstream {
            Some(up) => root = up.from,
            None => break,
        }
    }
    supply_marks(q, root).into_iter().map(|m| (root, m)).collect()
}

/// The value of [`ProjectSupply`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatedSupply {
    /// Where it comes from: its origin, else that of the first infeed in the order of the drawing that names one; `None`
    /// where neither does.
    pub home: Option<Id<ExternalRef>>,
    /// AC, or DC at a frequency of 0. A project without a supply gets one of AC with the first value typed.
    pub current: AcDc,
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
        let first = || {
            let marks = q
                .functions()
                .iter()
                .map(|(f, _)| f)
                .filter(|f| is_supply_mark(q, *f));
            let named = marks.filter(|f| !supply_origin(q, *f).is_empty());
            match &q
                .functions()
                .get(named.min_by_key(|f| (first_drawn_at(q, *f), *f))?)?
                .kind
            {
                FunctionKind::Ip(ip) => ip.external,
                _ => None,
            }
        };
        Arc::new(StatedSupply {
            home: origin.and_then(|o| o.source).or_else(first),
            current: if supply.is_some_and(|s| s.frequency == Dec3::ZERO) {
                AcDc::Dc
            } else {
                AcDc::Ac
            },
            upstream_rating: origin.and_then(|o| o.upstream_rating),
        })
    }
}
