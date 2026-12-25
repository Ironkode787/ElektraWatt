// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fittings of the tube ends (doc 11 §2.4 rule 8, §5.4): a port's physical data ([`port_data`], which EW-FL-006
//! reads too), the open ends of the tubes and the ends listed instead ([`tube_ends`]), and which fitting parts fit an
//! open end and in which order ([`fits`], [`fitting_order`]). The proposal's offers come from the project, My parts and
//! the installed libraries, which the session reads; this module orders what it is given.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::{Ident, NaturalKey, natural_key};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, FittingData, FittingForm, FittingSide, FluidPortData, FluidPortRole,
    Function, FunctionKind, Junction, PortConnection,
};
use ew_units::Nm;

use crate::fluid_printed::PortSize;
use crate::fluid_rows::{TubeEnd, TubeRow, TubeRows};
use crate::port_ends::{JointMisfit, PortEnd, joint_misfit};
use crate::{FunctionCps, Q};

/// The physical data of the port `port` of function `f` (doc 11 §2.6 rule 7, §5.4 `port_data`), read per datum: on a
/// valve, its module's entry gives the connection (its thread or push-in size) where it says what the port is or names a
/// size of it, and the nominal flow where it gives one, the device's own part's entry each datum the module's leaves out
/// (a terminal whose base is push-in still passes the flow of the valve on it); `None` where neither part names the
/// port.
pub fn port_data(q: &Q, f: Id<Function>, port: &str) -> Option<FluidPortData> {
    let (own, module) = port_entries(q, f, port)?;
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

/// What the two parts that can name the port `port` of function `f` say of it: the device's own part's entry, and, for a
/// valve at a position of a terminal, the module's entry for that position, else the module's entry with no position,
/// which holds for every position without one of its own (doc 07 §5.14.1 rule 2). The parts name a port as their own
/// data do: one that the project prints under another name (an override of the function) is looked up by the name it had.
fn port_entries(
    q: &Q,
    f: Id<Function>,
    port: &str,
) -> Option<(Option<FluidPortData>, Option<FluidPortData>)> {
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
    Some((entry(dev, None), module))
}

/// The working ports of function `f` that its own part and the terminal it stands on say to be another thing
/// ([`PortEnd`]: what the port is, its thread or its diameter), each with what the own part says and what the
/// terminal's says (EW-FL-029): a working port is on the valve or on the base, so one of the two is wrong. A valve's
/// supply and exhaust ports are not the terminal's own of these numbers, which feed its galleries. In the function's
/// port order; empty for a device on no terminal, and where one of the two says nothing.
pub fn port_disagreements(q: &Q, f: Id<Function>) -> Vec<(String, PortEnd, PortEnd)> {
    (q.get::<FunctionCps>(f).iter())
        .filter(|cp| {
            matches!(
                cp.port_role,
                Some(FluidPortRole::Working2 | FluidPortRole::Working4)
            )
        })
        .filter_map(|cp| {
            let (own, module) = port_entries(q, f, &cp.designation)?;
            let read =
                |d: Option<FluidPortData>| d.filter(names_port).map(|d| PortEnd::read(Some(&d), false));
            let (own, module) = (read(own)?, read(module)?);
            let sizes = (own.size(), module.size());
            let differ = own.what != module.what || matches!(sizes, (Some(a), Some(b)) if a != b);
            differ.then(|| (cp.designation.clone(), own, module))
        })
        .collect()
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
    /// The device and the port's own name.
    pub at: (Id<Device>, String),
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
    /// The device and the port's own name.
    pub at: (Id<Device>, String),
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
            // A fitting set stays until a person takes it off: one that does not go there is EW-FL-031's.
            if end.fitting.is_some() || !wants_fitting(q, end) {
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
                        at: (device, end.port.clone()),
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
                at: (device, end.port.clone()),
                port: end.text.clone(),
                why,
            });
        }
    }
    (open, listed)
}

/// Whether the tube end `end` wants a fitting it does not have (rule 21): a port that takes the tube itself wants none,
/// and a fitting that does not go there by its kind ([`fitting_misfit`]) counts as none.
pub fn wants_fitting(q: &Q, end: &TubeEnd) -> bool {
    if end.what.takes_tube() {
        return false;
    }
    let set = end.fitting.and_then(|p| q.parts().get(p));
    match (end.fitting, set.as_ref().and_then(|p| fitting_data(&p.item))) {
        (None, _) => true,
        (Some(_), Some(f)) => fitting_misfit(f, &end.what) == Some(JointMisfit::Kind),
        (Some(_), None) => false,
    }
}

/// The fitting data of a part.
pub fn fitting_data(part: &ew_schema::Part) -> Option<&FittingData> {
    part.sections.fluid.as_ref()?.fitting.as_ref()
}

/// What a fitting is at the port it is set at (rule 21): its thread, external where its part does not say, or its stem.
/// One for tubes alone, a union or a T without a thread, holds a stem as a push-in port holds one: of the sizes it
/// takes, `at`'s where that is among them.
pub fn fitting_end(fitting: &FittingData, at: &PortEnd) -> PortEnd {
    let what = match &fitting.connection {
        Some(FittingSide::Stem) => PortConnection::Stem,
        Some(FittingSide::InternalThread) => PortConnection::InternalThread,
        None if fitting.port_thread.is_none() && !fitting.further_tubes.is_empty() => PortConnection::PushIn,
        None | Some(FittingSide::ExternalThread | FittingSide::Unknown(_)) => PortConnection::ExternalThread,
    };
    let diameter = match what {
        PortConnection::Stem => fitting.stem_od,
        PortConnection::PushIn => (fitting.tube_od.iter().chain(&fitting.further_tubes))
            .find(|od| Some(**od) == at.diameter)
            .copied()
            .or(fitting.tube_od),
        _ => None,
    };
    PortEnd {
        said: fitting.connection.is_some() || what == PortConnection::PushIn,
        thread: (fitting.port_thread.clone()).filter(|_| {
            matches!(
                what,
                PortConnection::ExternalThread | PortConnection::InternalThread
            )
        }),
        diameter,
        what: Some(what),
    }
}

/// How the fitting `fitting`, set at the port `at`, does not go with it (doc 11 §2.8 rules 21, 22 and 24), by the match
/// of a joint's two ends ([`joint_misfit`]). The proposal asks it ([`fits`]), EW-FL-031 names a kind that differs and
/// EW-FL-006 a size.
///
/// A kind that differs counts where one of the two says what it is, or where the port takes a tube itself; between a
/// fitting and a port that both say nothing the threads alone are compared, as before a part could say it.
pub fn fitting_misfit(fitting: &FittingData, at: &PortEnd) -> Option<JointMisfit> {
    let own = fitting_end(fitting, at);
    let misfit = joint_misfit(&own, at)?;
    if misfit != JointMisfit::Kind || own.said || at.said || at.takes_tube() {
        return Some(misfit);
    }
    let (a, b) = (own.thread.as_ref()?, at.thread.as_ref()?);
    let words = |t: &Ident| PortSize::Thread(t.as_str().to_uppercase());
    (!a.as_str().eq_ignore_ascii_case(b.as_str())).then(|| JointMisfit::Size(words(a), words(b)))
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

/// A tee of tubes: a junction more than two tube ends meet at.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TubeTee {
    /// The tee.
    pub junction: Id<Junction>,
    /// The tubes that end there by their place in [`TubeRows`], one per end, in its order.
    pub tubes: Vec<usize>,
    /// The outer diameters of `tubes`, in their order; `None` where one has none.
    pub ods: Option<Vec<Nm>>,
}

/// Every tee of the project's tubes, by its record: the one reading of the tees and the sizes that meet there, for Propose
/// fittings… ([`open_tees`]) and the check of a tee's part (EW-FL-006, doc 11 §2.8 rule 24).
pub fn tube_tees(q: &Q) -> Vec<TubeTee> {
    let rows = q.get::<TubeRows>(());
    let mut at: BTreeMap<Id<Junction>, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        for end in [&r.from, &r.to] {
            if let EndpointKey::Junction(j) = end.at {
                at.entry(j).or_default().push(i);
            }
        }
    }
    (at.into_iter())
        .filter(|(_, ends)| ends.len() > 2)
        .map(|(junction, tubes)| TubeTee {
            junction,
            ods: (tubes.iter())
                .map(|i| rows[*i].props.od.as_ref().map(|o| o.value))
                .collect(),
            tubes,
        })
        .collect()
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
    let mut open = tube_tees(q);
    open.retain(|t| {
        (t.tubes.iter()).any(|i| tubes.is_empty() || tubes.contains(&rows[*i].id))
            && q.junctions().get(t.junction).is_some_and(|j| j.fitting.is_none())
    });
    let unsized_tubes: BTreeSet<usize> = (open.iter().flat_map(|t| &t.tubes))
        .copied()
        .filter(|i| rows[*i].props.od.is_none())
        .collect();
    let tees = open.into_iter().filter_map(|t| {
        let mut ods = t.ods?;
        ods.sort_unstable();
        Some(OpenTee {
            junction: t.junction,
            ods,
        })
    });
    let short = crate::short_names(q);
    let names = unsized_tubes.into_iter().map(|i| rows[i].name_arg(q, &short));
    (tees.collect(), names.collect())
}

/// Whether a fitting part's data fits a tee of the tubes `ods`, the smallest first: it takes these tubes and no other,
/// and has no thread or stem beside them, which would stay open.
pub fn fits_tee(fitting: &FittingData, ods: &[Nm]) -> bool {
    if fitting.port_thread.is_some() || fitting.connection.is_some() {
        return false;
    }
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
    let port = PortEnd {
        what: Some(if external {
            PortConnection::ExternalThread
        } else {
            PortConnection::InternalThread
        }),
        said: true,
        thread: thread.parse().ok(),
        diameter: None,
    };
    fitting.further_tubes.is_empty()
        && fitting.tube_od == Some(od)
        && fitting_end(fitting, &port).size().is_some()
        && port.size().is_some()
        && fitting_misfit(fitting, &port).is_none()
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
