// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an end of a pneumatic part is (doc 11 §2.8): what a port is and its size ([`port_end`]), and the **joints**,
//! the fluid lines that are no tube because one of their ends goes into the port at the other ([`port_mounted`]). Every
//! reader asks here: the tubes and all their lists, the fittings, the page, the checks and Drive a cylinder….

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::{Ident, natural_key};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, Dir4, FluidPortData, FnDef, Function, FunctionKind, LengthSource,
    NumberSpec, Part, PortConnection, Representation,
};
use ew_units::{Nm, Orient2, Pt2};

use crate::fluid::is_fluid;
use crate::fluid_printed::PortSize;
use crate::nets::ends;
use crate::{CpRef, FunctionCps, Q, RepDrawnCp, short_tag};

/// What a port of a device is, by its part's data, else by its function (rules 1 and 2).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PortEnd {
    /// What it is; `None` where neither says it. Never a value of a newer format, which is read as absent.
    pub what: Option<PortConnection>,
    /// Whether the part says it in so many words (`connection`), not by its sizes or its function alone.
    pub said: bool,
    /// Its thread as the data write it; none where the part says that the port is another thing.
    pub thread: Option<Ident>,
    /// Its diameter: of the tube a push-in takes (outer), of a stem, of the tube a barb takes (inner).
    pub diameter: Option<Nm>,
}

impl PortEnd {
    /// The port whose data are `data`, on a function that closes the port it stands in (`closes`, [`closes_its_port`]).
    /// Where the part says what it is, that word's size alone is read.
    pub fn read(data: Option<&FluidPortData>, closes: bool) -> PortEnd {
        let word =
            (data.and_then(|d| d.connection.clone())).filter(|c| !matches!(c, PortConnection::Unknown(_)));
        let said = word.is_some();
        let (thread, od, barb) = data.map_or((None, None, None), |d| {
            (d.thread.clone(), d.push_in_od, d.barb_id)
        });
        let what = word.or(if od.is_some() {
            Some(if closes {
                PortConnection::Stem
            } else {
                PortConnection::PushIn
            })
        } else if closes {
            Some(PortConnection::ExternalThread)
        } else if thread.is_some() {
            Some(PortConnection::InternalThread)
        } else {
            barb.map(|_| PortConnection::Barb)
        });
        let threaded = matches!(
            what,
            Some(PortConnection::InternalThread | PortConnection::ExternalThread)
        );
        PortEnd {
            thread: thread.filter(|_| threaded || !said),
            diameter: match what {
                Some(PortConnection::PushIn | PortConnection::Stem) => od,
                Some(PortConnection::Barb) => barb,
                _ => None,
            },
            what,
            said,
        }
    }

    /// Whether it goes into another part's port itself, without a tube and without a fitting: an external thread or a
    /// stem.
    pub fn goes_in(&self) -> bool {
        matches!(
            self.what,
            Some(PortConnection::ExternalThread | PortConnection::Stem)
        )
    }

    /// Whether it takes a tube itself, so that no fitting is needed there: a push-in or a barb.
    pub fn takes_tube(&self) -> bool {
        matches!(self.what, Some(PortConnection::PushIn | PortConnection::Barb))
    }

    /// The outer diameter of the tube it takes: a push-in's.
    pub fn push_in(&self) -> Option<Nm> {
        self.diameter
            .filter(|_| self.what == Some(PortConnection::PushIn))
    }

    /// What it is with its size; `None` where one of the two is not given.
    pub fn size(&self) -> Option<PortSize> {
        let thread = || self.thread.as_ref().map(|t| t.as_str().to_uppercase());
        match self.what.as_ref()? {
            PortConnection::InternalThread => thread().map(PortSize::Thread),
            PortConnection::ExternalThread => thread().map(PortSize::ExternalThread),
            PortConnection::PushIn => self.diameter.map(PortSize::PushIn),
            PortConnection::Stem => self.diameter.map(PortSize::Stem),
            PortConnection::Barb => self.diameter.map(PortSize::Barb),
            PortConnection::Unknown(_) => None,
        }
    }

    /// It in words with its size ("port thread G1/8"), else what it is alone ("an internal thread").
    pub fn words(&self) -> Text {
        if let Some(size) = self.size() {
            return size.words();
        }
        match self.what {
            Some(PortConnection::InternalThread) => text!("port-kind-thread"),
            Some(PortConnection::ExternalThread) => text!("port-kind-external"),
            Some(PortConnection::PushIn) => text!("port-kind-push-in"),
            Some(PortConnection::Stem) => text!("port-kind-stem"),
            Some(PortConnection::Barb) => text!("port-kind-barb"),
            Some(PortConnection::Unknown(_)) | None => text!("port-kind-unsaid"),
        }
    }
}

/// The member of a port's data that holds the size of what it is (rule 1); `None` for a value of a newer format.
pub fn port_size_member(what: &PortConnection) -> Option<&'static str> {
    match what {
        PortConnection::InternalThread | PortConnection::ExternalThread => Some("thread"),
        PortConnection::PushIn | PortConnection::Stem => Some("push_in_od"),
        PortConnection::Barb => Some("barb_id"),
        PortConnection::Unknown(_) => None,
    }
}

/// Whether a part of the pieces `pieces` closes the port it stands in ([`port_end`]'s reading of a part that says
/// nothing): a silencer's, a plug's.
pub fn part_closes(pieces: &crate::part_fields::Pieces) -> bool {
    pieces.0.iter().flatten().any(closes_its_port)
}

/// Whether a function with the FnDef `def` closes the port it stands in: a fluid fitting (its category `FluidFitting`)
/// with one fluid port, as a silencer, a plug and an open exhaust are. Its port goes in where its part does not say
/// what it is (rule 2); nothing else asks for a category.
fn closes_its_port(def: &FnDef) -> bool {
    def.category.0.as_str() == "FluidFitting"
        && def.cps.iter().filter(|c| is_fluid(&c.discipline)).count() == 1
}

/// What the port `port` of function `f` is ([`PortEnd`]), by the data its parts give it ([`crate::port_data`]: the
/// valve's or its terminal's), else by its function.
pub fn port_end(q: &Q, f: Id<Function>, port: &str) -> PortEnd {
    let closes = (q.functions().get(f))
        .and_then(|x| q.fndefs().get(x.def))
        .is_some_and(|d| closes_its_port(&d.item));
    PortEnd::read(crate::port_data(q, f, port).as_ref(), closes)
}

/// What the port CP `idx` of `def` is on a device made from the part `part` ([`port_end`] before the device is there).
pub fn part_port_end(part: &Part, def: &FnDef, idx: u16) -> PortEnd {
    let name = def
        .cps
        .iter()
        .find(|c| c.idx == idx)
        .map(|c| c.designation.as_str());
    let ports = part
        .sections
        .fluid
        .as_ref()
        .map(|f| &f.ports[..])
        .unwrap_or_default();
    let data = ports
        .iter()
        .find(|p| p.position.is_none() && Some(p.designation.as_str()) == name);
    PortEnd::read(data, closes_its_port(def))
}

/// The name of the port `at` ("2"); empty for one its function does not have.
pub fn port_name(q: &Q, at: CpRef) -> String {
    (q.get::<FunctionCps>(at.function).iter())
        .find(|c| c.idx == at.idx)
        .map_or_else(String::new, |c| c.designation.clone())
}

/// The device of the port `at`.
pub fn port_device(q: &Q, at: CpRef) -> Option<Id<Device>> {
    q.functions().get(at.function)?.device
}

/// A joint: an end of one device that stands in a port of another, drawn as a fluid line and no tube (rule 5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Joint {
    /// The end that goes in.
    pub end: CpRef,
    /// The port it stands in.
    pub port: CpRef,
    /// Whether it is pushed in (a stem), not screwed in.
    pub pushed: bool,
}

/// The port at the end `at` of a fluid line, with what it is; `None` for a tee and for an interruption point, which are
/// no port.
pub fn line_port(q: &Q, at: EndpointKey) -> Option<(CpRef, PortEnd)> {
    let cp = CpRef::of(at)?;
    let f = q.functions().get(cp.function)?;
    if matches!(f.kind, FunctionKind::Ip(_)) {
        return None;
    }
    Some((cp, port_end(q, cp.function, &port_name(q, cp))))
}

/// The two ports of fluid line `c`, each with what it is, where both its ends are ports and they are not one device's:
/// a line that can be a joint, whatever is set on it.
pub fn port_to_port(q: &Q, c: &Connection) -> Option<[(CpRef, PortEnd); 2]> {
    if !matches!(c.kind, ConnectionKind::Fluid(_)) {
        return None;
    }
    let (a, b) = ends(c)?;
    let (a, b) = (line_port(q, a)?, line_port(q, b)?);
    let (da, db) = (port_device(q, a.0), port_device(q, b.0));
    (a.0.function != b.0.function && (da.is_none() || da != db)).then_some([a, b])
}

/// The joint fluid line `c` would be without a tube of its own ([`own_tube`]): exactly one of its two ends goes in and
/// the other is a port of another device.
pub fn could_be_joint(q: &Q, c: &Connection) -> Option<Joint> {
    let [a, b] = port_to_port(q, c)?;
    let of = |end: &(CpRef, PortEnd), port: &(CpRef, PortEnd)| Joint {
        end: end.0,
        port: port.0,
        pushed: end.1.what == Some(PortConnection::Stem),
    };
    match (a.1.goes_in(), b.1.goes_in()) {
        (true, false) => Some(of(&a, &b)),
        (false, true) => Some(of(&b, &a)),
        _ => None,
    }
}

/// Whether fluid line `c` has a tube of its own: a tube value set on it, a length typed or a number of one's own.
pub fn own_tube(c: &Connection) -> bool {
    let ConnectionKind::Fluid(line) = &c.kind else {
        return false;
    };
    !line.tube.is_empty() || line.length != LengthSource::Missing || matches!(c.number, NumberSpec::Frozen(_))
}

/// Whether a fitting is set at an end of fluid line `c`.
fn fitted(c: &Connection) -> bool {
    matches!(&c.kind, ConnectionKind::Fluid(l) if l.fitting_a.is_some() || l.fitting_b.is_some())
}

/// The joint fluid line `c` is (rule 5), so that it is no tube: it is cut, marked, numbered and counted as none. `None`
/// for a tube and for every other line. A person who wants the device away from the port gives the line a tube of its
/// own ([`own_tube`]). A line with a fitting stays a tube too where a part's word would make the joint: the fitting was
/// set for that tube, and no list may lose it because the part's word changed. Sizes do not decide: two that differ are
/// a joint with a finding.
pub fn port_mounted(q: &Q, c: &Connection) -> Option<Joint> {
    if own_tube(c) {
        return None;
    }
    let joint = could_be_joint(q, c)?;
    let said = || port_end(q, joint.end.function, &port_name(q, joint.end)).said;
    (!fitted(c) || !said()).then_some(joint)
}

/// What an end is, as the form a sentence picks its words by; one nothing is said of reads as an internal thread, what
/// every port was taken for.
pub fn end_form(end: &PortEnd) -> &'static str {
    match end.what {
        Some(PortConnection::ExternalThread) => "external",
        Some(PortConnection::PushIn) => "push_in",
        Some(PortConnection::Stem) => "stem",
        Some(PortConnection::Barb) => "barb",
        _ => "internal",
    }
}

/// How two ends that meet do not go together ([`joint_misfit`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JointMisfit {
    /// Neither is the other's counterpart: a thread at a push-in, a stem at a thread, either at a barb, two studs.
    Kind,
    /// Their sizes differ: the first's and the second's.
    Size(PortSize, PortSize),
}

/// What does not go together where the ends `a` and `b` meet (rules 14, 21 and 22): a joint's end and its port, a
/// fitting and the port it is set at ([`crate::fitting_misfit`]). The one match of two ends: one goes in and the other
/// is its counterpart, of one size. `None` where they fit, and where what one of them is or a size is not given.
pub fn joint_misfit(a: &PortEnd, b: &PortEnd) -> Option<JointMisfit> {
    let takes = match a.what.as_ref()? {
        PortConnection::Stem => PortConnection::PushIn,
        PortConnection::PushIn => PortConnection::Stem,
        PortConnection::ExternalThread => PortConnection::InternalThread,
        PortConnection::InternalThread => PortConnection::ExternalThread,
        PortConnection::Barb | PortConnection::Unknown(_) => {
            return b.what.as_ref().map(|_| JointMisfit::Kind);
        }
    };
    if *b.what.as_ref()? != takes {
        return Some(JointMisfit::Kind);
    }
    let (a, b) = (a.size()?, b.size()?);
    (a.clone().counterpart().as_ref() != Some(&b)).then_some(JointMisfit::Size(a, b))
}

/// Joint `goes` in port `port` of `on` in words: "-201R1 is screwed into port A of -201M1 without a tube.", a stem's
/// "pushed".
pub fn joint_words(pushed: bool, goes: TextArg, port: String, on: TextArg) -> Text {
    if pushed {
        text!("joint-pushed", goes, port, on)
    } else {
        text!("joint-screwed", goes, port, on)
    }
}

/// Why neither of the ends `a` and `b`, which both go in, goes into the other (rule 22): "Port 2 of -201R1 and port 1
/// of -201P3 both have an external thread: …".
pub fn both_go_in(q: &Q, a: &(CpRef, PortEnd), b: &(CpRef, PortEnd)) -> Text {
    let port = |e: &(CpRef, PortEnd)| port_name(q, e.0);
    let of = |e: &(CpRef, PortEnd)| port_device(q, e.0).map_or_else(String::new, |d| short_tag(q, d));
    let stem = |e: &(CpRef, PortEnd)| e.1.what == Some(PortConnection::Stem);
    let (a, b) = if stem(a) && !stem(b) { (b, a) } else { (a, b) };
    let (pa, da, pb, db) = (port(a), of(a), port(b), of(b));
    match (stem(a), stem(b)) {
        (false, false) => text!("both-ends-threads", pa, da, pb, db),
        (false, true) => text!("both-ends-thread-stem", pa, da, pb, db),
        _ => text!("both-ends-stems", pa, da, pb, db),
    }
}

/// The joints of the project ([`port_mounted`]), in the natural order of the devices that go in, then of the ports they
/// stand in.
pub fn joints(q: &Q) -> Vec<Joint> {
    let mut out: Vec<Joint> = (q.connections().iter())
        .filter_map(|(_, c)| port_mounted(q, c))
        .collect();
    out.sort_by_cached_key(|j| {
        let tag = port_device(q, j.end).map_or_else(String::new, |d| short_tag(q, d));
        (natural_key(&tag), j.end, j.port)
    });
    out
}

/// The port the device `device` stands in ([`port_mounted`]); of several, the first of its own ports'. `None` for a
/// device that goes into none.
pub fn mounted_port(q: &Q, device: Id<Device>) -> Option<CpRef> {
    (q.idx().functions_of_device(device))
        .flat_map(|f| q.idx().connected_cps_of_function(f))
        .flat_map(|(_, lines)| lines)
        .filter_map(|c| port_mounted(q, q.connections().get(c)?))
        .filter(|j| port_device(q, j.end) == Some(device))
        .min_by_key(|j| (j.end, j.port))
        .map(|j| j.port)
}

/// Why a drawn device cannot be turned round ([`turnable`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoTurn {
    /// Its symbol does not draw exactly two connection points, both fluid ports of one function.
    Ports,
    /// Its function is drawn by another symbol too, whose lines would change ports.
    Twice,
    /// Its ports do not point away from each other.
    Opposite,
}

/// Two ports of a function, each by its connection point and with its place on the page.
type TwoPorts = [(u16, Pt2); 2];

/// The function whose two ports `rep` draws and each port with its place on the page, where Turn it round can turn it
/// (rule 15), so that each port comes to stand where the other stood, its line leaving it the same way; else why not.
pub fn turnable(q: &Q, rep: &Representation) -> Result<(Id<Function>, TwoPorts), NoTurn> {
    let drawn = crate::drawn(q, rep).map(|(symbol, rep)| crate::rep_drawn_cps(&rep, &symbol));
    let fluid = |c: &RepDrawnCp| {
        (q.get::<FunctionCps>(c.function).iter()).any(|f| f.idx == c.idx && is_fluid(&f.discipline))
    };
    let [a, b] = drawn.as_deref().unwrap_or_default() else {
        return Err(NoTurn::Ports);
    };
    if a.function != b.function || !fluid(a) || !fluid(b) {
        return Err(NoTurn::Ports);
    }
    if q.idx().reps_of_function(a.function).nth(1).is_some() {
        return Err(NoTurn::Twice);
    }
    let away = |d: &Dir4| crate::oriented_dir(d, Orient2::R180);
    let opposite = a.dir.is_some() && a.dir.as_ref().and_then(away) == b.dir;
    let grid = q.pages().get(rep.page).map(|p| p.grid);
    let at = |c: &RepDrawnCp| crate::rep_point(rep, grid?, c.local);
    match (at(a), at(b)) {
        (Some(pa), Some(pb)) if opposite => Ok((a.function, [(a.idx, pa), (b.idx, pb)])),
        _ => Err(NoTurn::Opposite),
    }
}
