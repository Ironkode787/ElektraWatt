// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fittings of the tube ends (doc 11 §2.4 rule 8, §5.4): a port's physical data ([`port_data`], which EW-FL-006
//! reads too), the open ends of the tubes and the ends listed instead ([`tube_ends`]), and which fitting parts fit an
//! open end and in which order ([`fits`], [`fitting_order`]). The proposal's offers come from the project, My parts and
//! the installed libraries, which the session reads; this module orders what it is given.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, FittingData, FittingForm, FittingSide, FluidPortData, Function,
    FunctionKind, Junction,
};
use ew_units::Nm;

use crate::Q;
use crate::fluid_rows::{TubeEnd, TubeRow, TubeRows};

/// The physical data of the port `port` of function `f` (doc 11 §2.6 rule 7, §5.4 `port_data`), read per datum: on a
/// valve, its module's entry for the valve's position, else the module's entry with no position, which holds for every
/// position without one of its own (doc 07 §5.14.1 rule 2), gives the connection (its thread or push-in size) where it
/// says what the port is or
/// names a size of it, and the nominal flow where it gives one, the device's own part's entry each datum the module's leaves out
/// (a terminal whose base is push-in still passes the flow of the valve on it); `None` where neither part names the
/// port. The parts name a port as their own data do: one that the project prints under another name (an override of the
/// function) is looked up by the name it had.
pub fn port_data(q: &Q, f: Id<Function>, port: &str) -> Option<FluidPortData> {
    let function = q.functions().get(f)?;
    let device = function.device?;
    let renamed = (function.cp_overrides.iter())
        .find(|o| o.designation.as_ref().is_some_and(|d| d.as_str() == port))
        .and_then(|o| crate::base_cp_designation(q, f, o.idx));
    let port = renamed.as_deref().unwrap_or(port);
    let devices = q.devices();
    let parts = q.parts();
    let dev = devices.get(device)?;
    let entry = |d: &Device, position: Option<u16>| {
        d.parts.iter().find_map(|u| {
            parts
                .get(u.part.copy)?
                .item
                .sections
                .fluid
                .as_ref()?
                .ports
                .iter()
                .find(|p| p.designation.as_str() == port && p.position == position)
                .cloned()
        })
    };
    let position = dev.position.and_then(|p| u16::try_from(p).ok());
    let module = dev
        .parent
        .and_then(|m| devices.get(m))
        .zip(position)
        .and_then(|(m, p)| entry(m, Some(p)).or_else(|| entry(m, None)));
    let own = entry(dev, None);
    let Some(mut data) = module else {
        return own;
    };
    if let Some(own) = own {
        // What the port is and its size are one datum (§2.6 rule 7): the module's where it names one of them.
        if !names_port(&data) {
            data = FluidPortData {
                position: data.position,
                qn: data.qn,
                ..own.clone()
            };
        }
        data.qn = data.qn.or(own.qn);
    }
    Some(data)
}

/// Whether a port's data name what it is or a size of it.
fn names_port(d: &FluidPortData) -> bool {
    d.connection.is_some() || d.thread.is_some() || d.push_in_od.is_some() || d.barb_id.is_some()
}

/// One open end of a tube (doc 11 §2.4 rule 8): an end at a device's port whose line has no fitting there and whose
/// port has a thread, internal or, at an end that goes into a port itself, external (§2.8 rule 21).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpenEnd {
    /// The tube ([`TubeRow::id`]).
    pub tube: Id<Connection>,
    /// The line whose end it is.
    pub line: Id<Connection>,
    /// Whether it is the line's end a (`fitting_a`), else its end b.
    pub at_a: bool,
    /// The port as `DT:port`.
    pub port: String,
    /// The port's thread as its data writes it (`G1/8`).
    pub thread: String,
    /// Whether that thread is external: its fitting has the internal one.
    pub external: bool,
    /// The tube's outer diameter.
    pub od: Nm,
}

/// Why a tube end at a device's port gets no fitting proposed: listed, not guessed (doc 11 §2.4 rule 8).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NotProposed {
    /// The port's data names neither a thread nor a push-in size.
    NoThread,
    /// The device has no part.
    NoPart,
    /// The tube has no outer diameter.
    NoTubeSize,
    /// The end goes into a port itself ([`crate::PortEnd::goes_in`]) and no fitting goes on it that a proposal could
    /// choose: a stem, or a thread without a size.
    ScrewsIn,
}

/// A tube end listed instead of proposed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ListedEnd {
    /// The line whose end it is.
    pub line: Id<Connection>,
    /// Whether it is the line's end a.
    pub at_a: bool,
    /// Whether it goes into a port itself, as [`OpenEnd::external`] says of an open one.
    pub goes_in: bool,
    /// The port as `DT:port`.
    pub port: String,
    /// Why.
    pub why: NotProposed,
}

/// The ends of the tubes `tubes` (every tube of the project where empty), in the tube rows' order, from end first: the
/// open ends and the ends listed instead. An end at a tee or an interruption point, one whose line has a fitting there,
/// and one at a push-in port (it takes the tube itself) are neither.
pub fn tube_ends(q: &Q, tubes: &[Id<Connection>]) -> (Vec<OpenEnd>, Vec<ListedEnd>) {
    let rows = q.get::<TubeRows>(());
    let (mut open, mut listed) = (Vec::new(), Vec::new());
    for r in rows.iter().filter(|r| tubes.is_empty() || tubes.contains(&r.id)) {
        for end in [&r.from, &r.to] {
            let (EndpointKey::Cp(f, _), Some(device)) = (end.at, end.device) else {
                continue;
            };
            // An interruption point is no port (doc 11 §5.1).
            if q.functions()
                .get(f)
                .is_some_and(|x| matches!(x.kind, FunctionKind::Ip(_)))
            {
                continue;
            }
            let Some((line, at_a)) = tube_end_line(q, r, end) else {
                continue;
            };
            // A push-in port takes the tube itself: no fitting is proposed, and the lists say so ([`TubeEnd::what`]).
            if end.fitting.is_some() || end.what.takes_tube() {
                continue;
            }
            let has_part = |d: Id<Device>| q.devices().get(d).is_some_and(|d| !d.parts.is_empty());
            let module = q.devices().get(device).and_then(|d| d.parent);
            let why = match (&end.what.thread, r.props.od.as_ref()) {
                (None, _) if end.what.goes_in() => NotProposed::ScrewsIn,
                _ if !has_part(device) && !module.is_some_and(has_part) => NotProposed::NoPart,
                (Some(thread), Some(od)) => {
                    open.push(OpenEnd {
                        tube: r.id,
                        line,
                        at_a,
                        port: end.text.clone(),
                        thread: thread.as_str().to_owned(),
                        external: end.what.goes_in(),
                        od: od.value,
                    });
                    continue;
                }
                (Some(_), None) => NotProposed::NoTubeSize,
                _ => NotProposed::NoThread,
            };
            listed.push(ListedEnd {
                line,
                at_a,
                goes_in: end.what.goes_in(),
                port: end.text.clone(),
                why,
            });
        }
    }
    (open, listed)
}

/// The line of tube `r` whose end `end` is, and whether at its end a: where the fitting at that end is written
/// (`fitting_a` or `fitting_b`, the tube table's Fitting cells).
pub fn tube_end_line(q: &Q, r: &TubeRow, end: &TubeEnd) -> Option<(Id<Connection>, bool)> {
    let connections = q.connections();
    r.constituents.iter().find_map(|c| {
        let line = connections.get(*c)?;
        if !matches!(line.kind, ConnectionKind::Fluid(_)) {
            return None;
        }
        if EndpointKey::of(&line.a) == Some(end.at) {
            Some((*c, true))
        } else if EndpointKey::of(&line.b) == Some(end.at) {
            Some((*c, false))
        } else {
            None
        }
    })
}

/// A tee without a part (doc 11 §2.8 rule 21).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpenTee {
    /// The tee.
    pub junction: Id<Junction>,
    /// The outer diameters of its tubes, the smallest first.
    pub ods: Vec<Nm>,
}

/// The tees without a part that the tubes `tubes` (every tube of the project where empty) end at, by their record, and
/// the tubes without a size at such a tee, by their names: a tee they end at is not among the first.
pub fn open_tees(q: &Q, tubes: &[Id<Connection>]) -> (Vec<OpenTee>, Vec<ew_l10n::TextArg>) {
    let rows = q.get::<TubeRows>(());
    let mut at: BTreeMap<Id<Junction>, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        for end in [&r.from, &r.to] {
            if let EndpointKey::Junction(j) = end.at {
                at.entry(j).or_default().push(i);
            }
        }
    }
    at.retain(|j, ends| {
        ends.len() > 2
            && ends
                .iter()
                .any(|i| tubes.is_empty() || tubes.contains(&rows[*i].id))
            && q.junctions().get(*j).is_some_and(|j| j.fitting.is_none())
    });
    let od = |i: usize| rows[i].props.od.as_ref().map(|o| o.value);
    let unsized_tubes: BTreeSet<usize> = at
        .values()
        .flatten()
        .copied()
        .filter(|i| od(*i).is_none())
        .collect();
    let tees = at.into_iter().filter_map(|(junction, ends)| {
        let mut ods = ends.into_iter().map(od).collect::<Option<Vec<Nm>>>()?;
        ods.sort_unstable();
        Some(OpenTee { junction, ods })
    });
    (
        tees.collect(),
        unsized_tubes.into_iter().map(|i| rows[i].name_arg()).collect(),
    )
}

/// Whether a fitting part's data fits a tee of the tubes `ods`, the smallest first: it takes these tubes and no other.
pub fn fits_tee(fitting: &FittingData, ods: &[Nm]) -> bool {
    let mut takes: Vec<Nm> = (fitting.tube_od.into_iter())
        .chain(fitting.further_tubes.iter().copied())
        .collect();
    takes.sort_unstable();
    takes == ods
}

/// Whether a fitting part's data fits an open end (doc 11 §2.4 rule 8, §2.8 rule 21): it is for one tube, its port
/// thread is the port's (compared without case) and the counterpart of it, internal for an `external` one, and its tube
/// size is the tube's outer diameter.
pub fn fits(fitting: &FittingData, thread: &str, external: bool, od: Nm) -> bool {
    let side = match &fitting.connection {
        None | Some(FittingSide::ExternalThread) => Some(false),
        Some(FittingSide::InternalThread) => Some(true),
        Some(FittingSide::Stem | FittingSide::Unknown(_)) => None,
    };
    side == Some(external)
        && fitting.further_tubes.is_empty()
        && fitting
            .port_thread
            .as_ref()
            .is_some_and(|t| t.as_str().eq_ignore_ascii_case(thread))
        && fitting.tube_od == Some(od)
}

/// Where a fitting part offered comes from, in the order a proposal takes them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FittingFrom {
    /// The project holds it.
    Project,
    /// My parts.
    Mine,
    /// An installed library.
    Library,
}

/// The order of the fitting parts that fit an end (doc 11 §5.4): a straight one (no form, or `straight`) before an
/// elbow, then the project's before My parts' before a library's, then the part number in natural order.
pub fn fitting_order(
    fitting: &FittingData,
    from: FittingFrom,
    number: &str,
) -> (bool, FittingFrom, NaturalKey) {
    let straight = matches!(fitting.form, None | Some(FittingForm::Straight));
    (!straight, from, natural_key(number))
}
