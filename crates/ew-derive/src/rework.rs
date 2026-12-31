// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list (doc 13 §3.5): what the fitter changes in a built cabinet between a release and now.
//!
//! [`wire_changes`] matches the wires of two states: a wire of now is the wire of the release with the same ID, and a
//! wire whose carrier changed (a junction edit) is the wire of the release that ends at the same two CPs, so it is not
//! pulled and added again. The same matching gives the wire numbers before and after a change that a preview lists
//! (doc 16 §7.6). [`rework`] builds one [`Points`] table across the two settled revisions per device so every end
//! comparison asks the connection point's printed name and place instead of its raw index, and reads the matched pairs
//! as the fitter's work, one [`ReworkItem`] per thing he does, in the
//! order he works ([`ReworkStep`]): a wire that only moved on a page or took another route, a new number, a change of
//! source that keeps the value and a renamed potential are no work and give no item. The parts of the devices, what they
//! sit on, their plugs, the bus cables and the tubes are compared beside the wires ([`part_work`], [`moved`],
//! [`tube_work`]), and so are what stands where in the cabinet with its holes, rails and ducts ([`cabinet`]) and what is
//! set on a device ([`settings`]). A fitter trusts the list, so [`rework_scope`] decides for every kind of record the format has: a row,
//! or a name in the line of what the list does not compare ([`crate::text::rework_not_listed`]).
//!
//! **The same wire for the fitter.** A wire of the release that is gone and a new wire are one wire to the fitter when
//! both are numbered and they have the same size, colour and wire part and one end on the same CP, and the same number
//! where either carries a number of one's own ([`same_wire`]): a person deleted
//! a wire and drew it to another pin, and the fitter loosens one end and lands it there. They are read as a kept wire,
//! so the row is a Move end; and a moved end of any kept wire whose cut length is now longer than the wire's is a
//! Replace that says by how much it is too short ([`ReworkReason::TooShort`]). The matched pairs are the one home of the
//! same wire in both states: what compares the two states by wire (a twin ferrule's partner) reads them (`Ids`).

mod cabinet;
mod moved;
mod reach;
mod scope;
mod settings;
mod words;

pub use cabinet::LeftOut;
pub use moved::{BusCable, BusEnd, Closed, CoreAt, PlugAt, Seat, SeatAt};
pub use scope::{NotListed, ReworkScope, rework_scope};

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_model::EndpointKey;
use ew_schema::{
    Carrier, ColourSpec, Connection, Csa, Device, Function, LengthSource, MountingSurface, OrderUnit,
    PartRef, SurfaceFeature, TubeSpec,
};
use ew_units::Dec3;

use self::cabinet::Cabinet;
use self::reach::{Run, reach};
use crate::bom::{DevicePartLines, LineSource};
use crate::fluid_rows::{TubeEnd, TubeLength, TubeRow, TubeRows};
use crate::joins::cp_label_with;
use crate::labels::{LabelRecord, LabelRows, LabelSet, LabelTarget};
use crate::nets::CpRef;
use crate::q::Q;
use crate::strip_bridges::StripBridges;
use crate::tag::Naming;
use crate::treatment::EndTreatment;
use crate::wire_record::{EndRecord, WireLength, WireRecord, WireRecordSet};
use crate::wires::{EndKind, PhysicalWire};

/// One wire of two states: its record in the earlier state (`before`, the release) and in the later one (`after`,
/// now); one of them is `None` for a wire that is gone or new. A record is a [`WireRecord`], or a bare [`PhysicalWire`]
/// where nothing more is read (a command's normaliser, doc 13 §2.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WirePair<'a, W = WireRecord> {
    /// The wire as it was.
    pub before: Option<&'a W>,
    /// The wire as it is.
    pub after: Option<&'a W>,
}

/// The wires of two states matched (see the module documentation): first the kept wires in the order of `after`, a
/// new wire among them where it stands; then the wires that are gone, in the order of `before`.
pub fn wire_changes<'a, W: AsRef<PhysicalWire>>(before: &'a [W], after: &'a [W]) -> Vec<WirePair<'a, W>> {
    matched(before, after, |w| w.as_ref().id, ends_key, ends_key)
}

/// The tubes of the two states, each pair once, matched as the wires are ([`wire_changes`]): by ID, else by the two ends.
pub fn tube_changes<'a>(before: &'a [TubeRow], after: &'a [TubeRow]) -> Vec<WirePair<'a, TubeRow>> {
    let ends = |t: &TubeRow| {
        let mut ends = [t.from.at, t.to.at];
        ends.sort();
        ends
    };
    matched(before, after, |t| t.id, ends, ends)
}

/// The things of two states matched as [`wire_changes`] says, a thing by its ID (`id`), else by its two ends
/// (`ends_before` in `before`, `ends_after` in `after`).
fn matched<'a, T, K: Ord>(
    before: &'a [T],
    after: &'a [T],
    id: impl Fn(&T) -> Id<Connection>,
    ends_before: impl Fn(&T) -> [K; 2],
    ends_after: impl Fn(&T) -> [K; 2],
) -> Vec<WirePair<'a, T>> {
    let by_id: BTreeMap<_, usize> = before.iter().enumerate().map(|(i, r)| (id(r), i)).collect();
    let mut taken = vec![false; before.len()];
    let mut found: Vec<Option<usize>> = after
        .iter()
        .map(|r| {
            let i = *by_id.get(&id(r))?;
            taken[i] = true;
            Some(i)
        })
        .collect();
    // A wire whose carrier changed keeps its two ends.
    let mut by_ends: BTreeMap<[K; 2], Vec<usize>> = BTreeMap::new();
    for (i, r) in before.iter().enumerate().filter(|(i, _)| !taken[*i]) {
        by_ends.entry(ends_before(r)).or_default().push(i);
    }
    for (slot, r) in found.iter_mut().zip(after) {
        if slot.is_none()
            && let Some(free) = by_ends.get_mut(&ends_after(r))
            && !free.is_empty()
        {
            let i = free.remove(0);
            taken[i] = true;
            *slot = Some(i);
        }
    }
    let mut out: Vec<WirePair<'a, T>> = found
        .into_iter()
        .zip(after)
        .map(|(i, r)| WirePair {
            before: i.map(|i| &before[i]),
            after: Some(r),
        })
        .collect();
    out.extend(
        before
            .iter()
            .zip(&taken)
            .filter(|(_, t)| !**t)
            .map(|(r, _)| WirePair {
                before: Some(r),
                after: None,
            }),
    );
    out
}

/// A connection point or junction in the shared space of two revisions (for [`matched`] and
/// [`moved::closure_changes`]): a point of `base` maps to `Now(...)` when it pairs with a point of `now`, else to
/// `BaseOnly(...)`, which never pairs with any point of `now`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum PointKey {
    Now(EndpointKey),
    BaseOnly(CpRef),
}

/// Which connection point of `now` each connection point of `base` is, across two settled revisions (doc 13 §3.5).
///
/// Built once per [`rework`] run from [`crate::FunctionCps`] of both states (reading each pin's printed
/// `Cp::designation`, keeping any program-assigned numbering-on overrides intact). Connection points are paired per
/// device (or per standalone function for functions without a device kept in both states), each point once, in order:
///
/// 1. the same function, pin in the part (else CP index) and printed name;
/// 2. the same function and printed name;
/// 3. the same printed name elsewhere on the device;
/// 4. the same function and pin renamed, only where the device prints the old name nowhere any more, and the part is
///    the same one or a version of it ([`crate::part_lay::is_version_of`]), neither state has a part, or the device's
///    own part was replaced (where Take off and connect again names both pins).
///
/// An end and a piece are two questions, not one: [`crate::pieces_after`] and `part_lay::may_be_one` (`part_pins.rs`,
/// `part_lay.rs`) decide during a command which template entry (`piece`) of a changed `Part` each `Function` record
/// attaches to while keeping contact kinds (NC, NO, main pole) apart. Here both states are already settled snapshots
/// where each kept function keeps its `Id<Function>`, and we pair the connection points of each kept device across
/// edits, maker swaps, partless devices, and device-level `cp_overrides` (which `pieces_after` never reads).
pub(super) struct Points {
    to_now: BTreeMap<CpRef, CpRef>,
    from_now: BTreeMap<CpRef, CpRef>,
}

impl Points {
    pub(super) fn of(base: &Q, now: &Q) -> Points {
        struct Point {
            cp: CpRef,
            pin: u16,
            name: String,
        }
        let collect = |q: &Q, other: &Q| {
            let mut out: BTreeMap<Result<Id<Device>, Id<Function>>, Vec<Point>> = BTreeMap::new();
            for f in q.functions().ids() {
                let Some(func) = q.functions().get(f) else {
                    continue;
                };
                let group = func.device.filter(|d| other.devices().get(*d).is_some()).ok_or(f);
                let cps = q.get::<crate::cps::FunctionCps>(f);
                let mut listed = BTreeSet::new();
                for c in cps.iter() {
                    listed.insert(c.idx);
                    let pin = c.pin.as_ref().map_or(c.idx, |(p, _)| *p);
                    out.entry(group).or_default().push(Point {
                        cp: CpRef::new(f, c.idx),
                        pin,
                        name: c.designation.to_lowercase(),
                    });
                }
                // Include any connected or overridden CP index not declared by `FunctionCps` (e.g. a bare box or
                // a page link whose definition omits index 0) as an unnamed point at its own index.
                let mut extra: BTreeSet<u16> = q
                    .idx()
                    .connected_cps_of_function(f)
                    .into_iter()
                    .map(|(i, _)| i)
                    .filter(|i| !listed.contains(i))
                    .collect();
                extra.extend(
                    func.cp_overrides
                        .iter()
                        .map(|o| o.idx)
                        .filter(|i| !listed.contains(i)),
                );
                for idx in extra {
                    out.entry(group).or_default().push(Point {
                        cp: CpRef::new(f, idx),
                        pin: idx,
                        name: String::new(),
                    });
                }
            }
            out
        };
        let part = |q: &Q, f: Id<Function>| {
            let func = q.functions().get(f)?;
            let d = q.devices().get(func.device?)?;
            let u = match func.added {
                None => d.own_part()?,
                Some(n) => d.parts.iter().find(|u| u.added == Some(n))?,
            };
            q.parts().get(u.part.copy).cloned()
        };
        let own = |q: &Q, f: Id<Function>| q.functions().get(f).is_some_and(|x| x.added.is_none());
        let same_part = |f: Id<Function>| match (part(base, f), part(now, f)) {
            // The own part replaced: Take off and connect again names both pins.
            (Some(b), Some(a)) => {
                (own(base, f) && own(now, f)) || b.id == a.id || crate::part_lay::is_version_of(&b, &a.item)
            }
            (None, None) => true,
            _ => false,
        };
        let (old_by_group, new_by_group) = (collect(base, now), collect(now, base));
        let mut to_now = BTreeMap::new();
        let mut from_now = BTreeMap::new();
        let none = Vec::new();
        for (group, old) in &old_by_group {
            let new = new_by_group.get(group).unwrap_or(&none);
            let mut paired: Vec<Option<usize>> = vec![None; old.len()];
            let mut free = vec![true; new.len()];
            for step in 0..4 {
                for (i, o) in old.iter().enumerate() {
                    if paired[i].is_some() {
                        continue;
                    }
                    let same = |n: &Point| match step {
                        0 => o.cp.function == n.cp.function && o.pin == n.pin && o.name == n.name,
                        1 => !o.name.is_empty() && o.cp.function == n.cp.function && o.name == n.name,
                        2 => !o.name.is_empty() && o.name == n.name,
                        _ => {
                            o.cp.function == n.cp.function
                                && o.pin == n.pin
                                && same_part(o.cp.function)
                                && (o.name.is_empty() || !new.iter().any(|x| x.name == o.name))
                        }
                    };
                    if let Some(j) = (0..new.len()).find(|j| free[*j] && same(&new[*j])) {
                        paired[i] = Some(j);
                        free[j] = false;
                    }
                }
            }
            for (o, j) in old.iter().zip(paired) {
                if let Some(a_cp) = j.map(|j| new[j].cp) {
                    to_now.insert(o.cp, a_cp);
                    from_now.insert(a_cp, o.cp);
                }
            }
        }
        Points { to_now, from_now }
    }

    /// The connection point of `now` that `b` of `base` is; `None` when the point is gone or did not pair.
    pub(super) fn in_now(&self, b: CpRef) -> Option<CpRef> {
        self.to_now.get(&b).copied()
    }

    /// The connection point of `base` that `a` of `now` was; `None` when the point is new or did not pair.
    pub(super) fn in_base(&self, a: CpRef) -> Option<CpRef> {
        self.from_now.get(&a).copied()
    }

    /// Key of `at` in `base` (`before = true`) or `now` (`before = false`) in the shared space of both revisions.
    pub(super) fn key(&self, at: EndpointKey, before: bool) -> PointKey {
        if !before {
            return PointKey::Now(at);
        }
        match at {
            EndpointKey::Cp(f, i) => match self.in_now(CpRef::new(f, i)) {
                Some(a) => PointKey::Now(a.key()),
                None => PointKey::BaseOnly(CpRef::new(f, i)),
            },
            EndpointKey::Junction(j) => PointKey::Now(EndpointKey::Junction(j)),
        }
    }
}

/// A wire's two end CPs in order, the key of a wire matched by its ends.
fn ends_key<W: AsRef<PhysicalWire>>(r: &W) -> [CpRef; 2] {
    let w = r.as_ref();
    let mut ends = [w.ends[0].cp, w.ends[1].cp];
    ends.sort();
    ends
}

/// What the fitter does (doc 13 §3.5), in the order a row with several changes takes the first that applies; the rows
/// stand in the order of [`ReworkAction::step`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ReworkAction {
    /// The metal of a face has no hole where a thing on it needs one.
    MakeHoles,
    /// A rail or a duct is new.
    Mount,
    /// A kept rail or duct goes to another place, with everything on it.
    MoveCarrier,
    /// Devices of one rail keep their order and stand further along it.
    Slide,
    /// A kept device goes to another location, to another device or to another place on it, or stands elsewhere in the
    /// cabinet or turned.
    MoveDevice,
    /// A kept terminal goes to another strip or past a neighbour in its own.
    MoveTerminal,
    /// An end of a kept wire comes off a device that is exchanged and goes back on the new one, as it was made.
    Reconnect,
    /// A device of the release is gone: it comes out.
    RemoveDevice,
    /// A terminal marker of the release is gone: the terminal comes off its strip.
    RemoveTerminal,
    /// A cable marker of the release is gone: the cable comes out.
    RemoveCable,
    /// A rail or a duct is gone.
    TakeOut,
    /// A kept rail or duct has another length, part or size.
    ReplaceCarrier,
    /// A kept device has another part of its own: the old one comes out, the new one goes in its place.
    ReplaceDevice,
    /// A kept terminal has another part of its own.
    ReplaceTerminal,
    /// A kept cable has another part of its own.
    ReplaceCable,
    /// Nothing stands in a hole of a door or a wall any more.
    CloseHole,
    /// A kept device has other parts beside its own (an auxiliary block, an end plate, a bridge), got or lost its own,
    /// or a port of it is closed another way.
    ChangeParts,
    /// A plug comes out of its input and goes into no other.
    Unplug,
    /// A wire of the release is gone.
    Pull,
    /// A bus cable of the release is gone.
    PullBus,
    /// A tube of the release is gone.
    PullTube,
    /// A kept wire runs over another core.
    ChangeCore,
    /// A kept wire changed its cross-section, colour or wire part, or is a core now and was none, or the other way round.
    Replace,
    /// A kept tube changed its size, material, colour or part.
    ReplaceTube,
    /// An end of a kept wire, bus cable or tube lands on another CP.
    MoveEnd,
    /// A plug goes from one input to another.
    MovePlug,
    /// An end of a kept wire, on the same CP, takes another treatment or part; an end of a kept tube another fitting, one
    /// of a kept bus cable another plug.
    RemakeEnd,
    /// The length changed.
    CheckLength,
    /// A wire or tube end's marker says another text.
    Remark,
    /// A device, terminal, strip or cable label or a plate says another text.
    Relabel,
    /// A value set on a device is another.
    CheckSetting,
    /// A device is new: it goes in.
    MountDevice,
    /// A terminal marker is new: the terminal goes on its strip.
    AddTerminal,
    /// A cable marker is new: the cable goes in.
    AddCable,
    /// A wire is new.
    Add,
    /// A bus cable is new.
    AddBus,
    /// A tube is new.
    AddTube,
    /// A plug goes into an input and came out of none.
    PlugIn,
}

/// The steps of the fitter's work in a built cabinet, in the order he works (doc 13 §3.5): the rework list stands in
/// this order, each step under its heading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ReworkStep {
    /// Drill and mount: the holes, and the rails, ducts, devices, terminals and cables that go in or to another place.
    Mount,
    /// Pull, take out and exchange: what comes out, what is replaced in its place, the holes that are closed, the parts
    /// beside a device's own, and the plugs, wires, bus cables and tubes that are gone.
    Pull,
    /// Move and re-make ends and plugs of what stays, and check the lengths.
    Ends,
    /// Add and replace: wires, bus cables and tubes laid new, and plugs put in.
    Add,
    /// Mark and set: markers and labels that say another text, and values set on a device.
    Mark,
}

impl ReworkStep {
    /// Every step, in the order of work.
    pub const ALL: [ReworkStep; 5] = [
        ReworkStep::Mount,
        ReworkStep::Pull,
        ReworkStep::Ends,
        ReworkStep::Add,
        ReworkStep::Mark,
    ];

    /// Its number in the order of work, from 1.
    pub fn number(self) -> usize {
        ReworkStep::ALL
            .iter()
            .position(|s| *s == self)
            .map_or(0, |i| i + 1)
    }
}

impl ReworkAction {
    /// The step of the work the action belongs to.
    pub fn step(self) -> ReworkStep {
        use ReworkAction as A;
        match self {
            A::MakeHoles
            | A::Mount
            | A::MoveCarrier
            | A::Slide
            | A::MoveDevice
            | A::MoveTerminal
            | A::MountDevice
            | A::AddTerminal
            | A::AddCable => ReworkStep::Mount,
            A::Reconnect
            | A::Pull
            | A::PullBus
            | A::PullTube
            | A::Unplug
            | A::RemoveDevice
            | A::RemoveTerminal
            | A::RemoveCable
            | A::TakeOut
            | A::ReplaceCarrier
            | A::ReplaceDevice
            | A::ReplaceTerminal
            | A::ReplaceCable
            | A::CloseHole
            | A::ChangeParts => ReworkStep::Pull,
            A::ChangeCore | A::MoveEnd | A::MovePlug | A::RemakeEnd | A::CheckLength => ReworkStep::Ends,
            A::Replace | A::ReplaceTube | A::Add | A::AddBus | A::AddTube | A::PlugIn => ReworkStep::Add,
            A::Remark | A::Relabel | A::CheckSetting => ReworkStep::Mark,
        }
    }
}

/// An end that lands on another CP ([`ReworkChange::End`]): the CP it leaves and the one it goes to, the CP where the
/// wire's other end stays, and what goes along with it as it is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MovedEnd {
    /// The CP it leaves (`-104A1-A1:2`), as the release has it.
    pub from: String,
    /// The CP it goes to, as it is now.
    pub to: String,
    /// The CP of the wire's other end, which stays; `None` when both ends move.
    pub stays: Option<String>,
    /// Its ferrule, twin ferrule or ring lug where it keeps it (the same treatment and part); `None` where it is made
    /// another way (a Re-make end change at its new CP says how) or takes none.
    pub made: Option<EndMade>,
    /// Whether it keeps its marker: it is marked, and its marker says what it said.
    pub marker: bool,
    /// Whether the marker of the end that stays does not say what it said (destination marking names the far end).
    pub stays_remarked: bool,
    /// Whether the end that stays is marked now; a remarked end that is not has lost its marker.
    pub stays_marked: bool,
    /// Whether the wire is replaced (a Replace row): a new wire is cut, both its ends made and marked anew, and then
    /// `stays`, `made` and `marker` say nothing.
    pub anew: bool,
}

/// One change of a kept thing, as the Change cell names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReworkChange {
    /// The cross-section, before and after.
    Size(Option<Csa>, Option<Csa>),
    /// The colour, before and after.
    Colour(Option<ColourSpec>, Option<ColourSpec>),
    /// The wire part, by its part number before and after.
    WirePart(Option<String>, Option<String>),
    /// An end that lands on another CP.
    End(MovedEnd),
    /// An end on the same CP made another way: the CP, and the end before and after.
    RemakeEnd(String, EndMade, EndMade),
    /// A marker on the same CP that says another text: the CP, and its texts before and after ([`texts_of`]; none: not
    /// marked).
    Remark(String, Vec<String>, Vec<String>),
    /// A label that says another text: its texts before and after.
    Relabel(Vec<String>, Vec<String>),
    /// The length of a wire, a cable or a tube, before and after.
    Length(WireLength, WireLength),
    /// The text of the plate at a device in the door: its lines before and after.
    Plate(Vec<String>, Vec<String>),
    /// The part of a device's own, by what it prints (its number), before and after; `None` without one.
    Part(Option<String>, Option<String>),
    /// The location of a device as it is printed (`+CAB`), before and after; `None` without one.
    Location(Option<String>, Option<String>),
    /// The device it sits on and where on it, before and after; the later one alone on the row of a device that goes in.
    Seat(Option<Seat>, Option<Seat>),
    /// How a port is closed, before and after; `None` for an open one.
    Closure(String, Option<Closed>, Option<Closed>),
    /// The input a plug sits in, before and after; `None` for one that sits in none.
    Plug(Option<PlugAt>, Option<PlugAt>),
    /// The core a wire runs over, before and after; `None` for a separate wire.
    Core(Option<CoreAt>, Option<CoreAt>),
    /// An end of a bus cable that goes to another port: the end it leaves and the one it goes to.
    BusEnd(Box<[BusEnd; 2]>),
    /// The plug at an end of a bus cable, by its part number, before and after.
    BusPlug(Box<BusEnd>, Option<String>, Option<String>),
    /// The two ends a cable that goes in or comes out joins as a bus cable.
    BusBetween(Box<[BusEnd; 2]>),
    /// Pieces of a part beside the device's own that go on it.
    Fit(Dec3, String),
    /// Pieces of a part beside the device's own that come off it.
    TakeOff(Dec3, String),
    /// A bridge that goes on the strip: the terminals it joins, and its part.
    FitBridge(String, Option<String>),
    /// A bridge that comes off the strip.
    TakeOffBridge(String, Option<String>),
    /// What a tube is (its material, size, colour and part), before and after; one of them alone on the row of a tube
    /// pulled or added; empty for a tube nothing is said of.
    Tube(Option<Text>, Option<Text>),
    /// An end of a tube that goes to another port.
    TubeEnd {
        /// The end it leaves.
        from: Text,
        /// The end it goes to.
        to: Text,
    },
    /// The fitting (or tee) at an end of a tube, by its part number, before and after.
    Fitting(Text, Option<String>, Option<String>),
    /// The marker at an end of a tube, before and after.
    TubeRemark(Text, Vec<String>, Vec<String>),
    /// Work in the cabinet or on a device's setting, as the action it asks for, in the words of the state each place of it
    /// belongs to ([`words`]).
    Layout(ReworkAction, Text),
}

/// An end as a Re-make end change prints it: its treatment, the size of its wire, the colour and stud of its part, the
/// twin partner's number (with its number in the release where that differs).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EndMade {
    /// The treatment.
    pub treatment: EndTreatment,
    /// The size of the wire it is made on: a ferrule of a gauge's size names the gauge with its area
    /// ([`crate::text::end_treatment`]).
    pub wire: Option<Csa>,
    /// The colour of its part.
    pub colour: Option<ColourSpec>,
    /// The stud of its part (a ring lug's).
    pub stud: Option<String>,
    /// The number of a twin ferrule's partner wire.
    pub partner: Option<String>,
    /// The partner wire's number in the release when it differs from `partner`.
    pub partner_was: Option<String>,
}

/// What a row of the rework list is about.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReworkSubject {
    /// A wire, as the row prints it (as the release had it for a pulled wire, as it is now for every other).
    Wire(Box<WireRecord>),
    /// The label of a device, terminal, strip or cable, by its label set and target (as the release had it for one that
    /// is gone, as it is now for every other).
    Label(LabelSet, LabelTarget),
    /// A device in both states whose parts, place or setting changed, or that is fitted now and was not, or the other way
    /// round; one that goes in or comes out without a label; the device of a plug or of a hole, a gland's cable.
    Device(Id<Device>),
    /// A rail or a duct (as the release had it for one that is gone, as it is now for every other).
    Carrier(Id<Carrier>),
    /// A face whose metal is new.
    Face(Id<MountingSurface>),
    /// A hole a person added to a face.
    Hole(Id<SurfaceFeature>),
    /// A bus cable, as the row prints it (as the release had it for one that is gone, as it is now for every other).
    Bus(Box<BusCable>),
    /// A tube, as the row prints it (as the release had it for one that is gone, as it is now for every other).
    Tube(Box<TubeRow>),
}

/// What a size or a colour that is not a wire's own follows ([`ReworkReason::Follows`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FollowedFrom {
    /// A connection the wire shares with other wires, by their numbers.
    Shared(Vec<String>),
    /// A potential's definition, by the potential's name.
    Potential(String),
    /// The project's rules: a profile's row, the project's default or the built-in one.
    Rules,
    /// The cable whose core it is, by the cable's tag.
    Cable(String),
    /// The workshop's stock, by the wire's size and colour (a wire part only).
    Stock,
}

/// A workshop setting a reason names ([`ReworkReason::Setting`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkshopSetting {
    /// Reserve per end.
    Reserve,
    /// Door loop.
    DoorLoop,
    /// Cut to: the cut increment.
    CutTo,
    /// Ferrules: the shop's ferrule rule.
    Ferrules,
    /// Two wires in one clamp.
    TwoWires,
    /// Stock.
    Stock,
}

/// Why a row of the rework list is there when nobody changed its wire by name (doc 13 §3.5): what other change it
/// follows from. Numbers and tags are those of the state that names them, the release's for what is gone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReworkReason {
    /// The twin ferrule's partner on the clamp `at` is pulled.
    PartnerPulled {
        /// The clamp.
        at: String,
        /// The partner's number.
        partner: String,
    },
    /// The twin ferrule's partner changed its size.
    PartnerResized {
        /// The clamp.
        at: String,
        /// The partner's current number.
        partner: String,
        /// Its number in the release when that differs from `partner`.
        was: Option<String>,
    },
    /// The twin ferrule's partner no longer lands on the clamp.
    PartnerLeft {
        /// The clamp.
        at: String,
        /// The partner's current number.
        partner: String,
        /// Its number in the release when that differs from `partner`.
        was: Option<String>,
    },
    /// The twin ferrule's partner on the clamp `at` lands there still, and one of the two is made on site, the other in
    /// the shop: a twin is never made of the two (doc 13 §4.3 rule 3).
    SiteApart {
        /// The clamp.
        at: String,
        /// The partner's current number.
        partner: String,
        /// Its number in the release when that differs from `partner`.
        was: Option<String>,
        /// The partner is the one made on site (else this wire is).
        partner_on_site: bool,
    },
    /// A wire that did not land on the clamp `at` in the release lands there now and shares the end's ferrule.
    Joined {
        /// The clamp.
        at: String,
        /// The other wire's number.
        wire: String,
    },
    /// The release's twin partner of the end's new partner on the clamp `at` is pulled, which freed the new partner.
    ClampPulled {
        /// The clamp.
        at: String,
        /// The pulled wire's number in the release.
        wire: String,
    },
    /// The release's twin partner of the end's new partner no longer lands on the clamp `at`.
    ClampLeft {
        /// The clamp.
        at: String,
        /// That wire's current number.
        wire: String,
        /// Its number in the release when that differs from `wire`.
        was: Option<String>,
    },
    /// The release's twin partner of the end's new partner on the clamp `at` changed its size.
    ClampResized {
        /// The clamp.
        at: String,
        /// That wire's current number.
        wire: String,
        /// Its number in the release when that differs from `wire`.
        was: Option<String>,
    },
    /// The part of the clamp `at` says other things of its clamp.
    ClampPart(String),
    /// A workshop setting that decides the row's change is another now.
    Setting(WorkshopSetting),
    /// The device an end landed on is gone, by its tag in the release.
    DeviceGone(String),
    /// The size (`size` true) or the colour is not set on the wire itself: it follows `from`.
    Follows {
        /// The size, else the colour.
        size: bool,
        /// What it follows.
        from: FollowedFrom,
    },
    /// The wire part is not named on the wire itself: it follows `from`.
    PartFollows(FollowedFrom),
    /// The wire part follows the workshop's stock, and no wire part of the stock matches the wire's size and colour:
    /// the lists name no part for it, as the package's line of the wire list says.
    NotInStock {
        /// The wire's size.
        csa: Option<Csa>,
        /// The wire's colour.
        colour: Option<ColourSpec>,
    },
    /// The thing is too short: its length now is `by` longer than in the release, by more than the reserve, so a new
    /// one is cut to reach `to`.
    TooShort {
        /// What is too short.
        of: LengthOf,
        /// How much longer.
        by: ew_units::Nm,
        /// The end it no longer reaches.
        to: Text,
    },
    /// The new length of a thing whose end moves is not known (no way, one that no longer holds, an estimate): the
    /// fitter checks that it reaches.
    LengthUnknown(LengthOf),
    /// Its way was laid for the wiring of the release; Route lays it again.
    WayGone,
    /// Route laid its way, which it had none of in the release.
    Laid,
    /// Route laid its way again: its run or its door crossing is another.
    Rerouted,
    /// Its stored way no longer holds, and why.
    WayStale(crate::layout::StaleWhy),
    /// The device an end of the thing lands on, its strip or the device that carries it stands elsewhere, by its tag.
    Moved(String),
    /// What held a point of the thing's way in the release that has moved, a duct with its face or the hinge of a door, by
    /// its name, and what became of it.
    Carrier(Text, CarrierFate),
    /// A thing goes, or a hole is made, where this one of the release stands, which comes out in a later step.
    Waits(Text),
    /// A thing goes, or a hole is made, where this one still stands, which goes elsewhere in the same step.
    StillThere(Text),
    /// A hole of another size is needed where a larger one is: nobody can drill it. Whether it needs a thread.
    LargerHole(bool),
}

/// What became of a duct or a door since the release ([`ReworkReason::Carrier`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarrierFate {
    /// It lies elsewhere.
    Moved,
    /// Another one is in its place.
    Replaced,
    /// It is gone.
    Removed,
}

/// What a length is of ([`ReworkReason::TooShort`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LengthOf {
    /// A wire.
    Wire,
    /// A cable, a bus cable, the lead of a plugged device.
    Cable,
    /// A tube.
    Tube,
}

/// One row of the rework list: an action on one wire, tube, device or label, the thing as the row prints it, and its
/// changes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReworkItem {
    /// What the fitter does.
    pub action: ReworkAction,
    /// What it is about.
    pub subject: ReworkSubject,
    /// What changed, in the order of [`ReworkAction`]; empty for a wire pulled or added; for a tube pulled or added what
    /// it is.
    pub changes: Vec<ReworkChange>,
    /// Why the row is there where nobody changed its wire by name; empty for every other row.
    pub reasons: Vec<ReworkReason>,
    /// Where a device goes in (Mount device: now) or comes out (Remove device: in the release): its places in the
    /// layout ([`crate::layout::device_places`]), which the row says before its changes; empty for every other row and a
    /// device not placed.
    pub places: Vec<crate::layout::DevicePlace>,
    /// The ends of the wire or tube as the row prints it (0 From, 1 To) whose marker says another text than in the
    /// release: the markers of a kept wire that the labels of the change print. Empty for one pulled or added and for
    /// every other row.
    pub remarked: Vec<u8>,
}

impl ReworkItem {
    /// A row of `changes` without reasons, places and markers.
    fn new(action: ReworkAction, subject: ReworkSubject, changes: Vec<ReworkChange>) -> ReworkItem {
        ReworkItem {
            action,
            subject,
            changes,
            reasons: Vec::new(),
            places: Vec::new(),
            remarked: Vec::new(),
        }
    }
}

/// The rework list between the release `base` and `now` (doc 13 §3.5): the wires of [`wire_changes`] that are laid
/// ([`wired`]), a wire gone and a new one that are the same wire for the fitter read as one ([`same_wire`]), as the
/// fitter's work, by the step of the work, then by action, then in the numbering order of the state each row prints.
/// What it compares beside them:
/// the labels ([`label_work`]), the parts and the place of every device in both states ([`part_work`]), the ends that come off an
/// exchanged device and go back on ([`reconnects`]), the plugs
/// ([`moved::plug_work`]), the bus cables ([`moved::bus_work`]) and the tubes ([`tube_work`]); [`rework_scope`] says for
/// every kind of record which of them compares it, or that the list names it as not compared. Every device it names, of the
/// release too, is named against one heading, that of the project as it is now ([`Cabinet::names`]).
pub fn rework(base: &Q, now: &Q) -> Vec<ReworkItem> {
    let (before, after) = (wired(base, base, now), wired(now, base, now));
    let numbers = |set: &[WireRecord]| -> BTreeMap<Id<Connection>, Option<String>> {
        set.iter().map(|r| (r.wire.id, r.number.clone())).collect()
    };
    let (numbers_before, numbers_now) = (numbers(&before), numbers(&after));
    let wire = |action, r: &WireRecord| ReworkItem {
        action,
        subject: ReworkSubject::Wire(Box::new(r.clone())),
        changes: Vec::new(),
        reasons: Vec::new(),
        places: Vec::new(),
        remarked: Vec::new(),
    };
    let points = Points::of(base, now);
    let wire_keys = |w: &WireRecord, before: bool| {
        let mut ends = w.wire.ends.map(|e| points.key(e.cp.key(), before));
        ends.sort();
        ends
    };
    let pairs = same_wire(
        base,
        now,
        &points,
        matched(
            &before,
            &after,
            |w| w.wire.id,
            |w| wire_keys(w, true),
            |w| wire_keys(w, false),
        ),
    );
    let cabinet = Cabinet::of(base, now, &points);
    let (names_before, names_now) = (cabinet.names(base), cabinet.names(now));
    let states = Pair {
        base: State::of(base, &before, &numbers_before, &names_before),
        now: State::of(now, &after, &numbers_now, &names_now),
        ids: Ids::of(&pairs),
        points: &points,
    };
    let mut items: Vec<ReworkItem> = pairs
        .into_iter()
        .filter_map(|pair| match (pair.before, pair.after) {
            (Some(b), None) => Some(wire(ReworkAction::Pull, b)),
            (None, Some(a)) => Some(wire(ReworkAction::Add, a)),
            (Some(b), Some(a)) => {
                let (mut changes, remarked) = changes(&states, b, a);
                let landed: Vec<Text> = (changes.iter())
                    .filter_map(|c| match c {
                        ReworkChange::End(m) => Some(Text::bare(m.to.clone())),
                        _ => None,
                    })
                    .collect();
                // A core is cut with its cable, whose row says whether it reaches ([`part_work`]).
                let ends = if a.wire.core.is_some() {
                    Vec::new()
                } else {
                    wire_ends(now, a, &names_now)
                };
                let way = crate::layout::stored_way(base, &b.wire).filter(|_| a.wire.core.is_none());
                let reach = reach(
                    &cabinet,
                    &Run {
                        of: LengthOf::Wire,
                        ends: &ends,
                        landed: &landed,
                        way: way.as_deref(),
                        was: reach::Length::of_wire(base, b.length),
                        is: reach::Length::of_wire(base, a.length),
                    },
                );
                // Two lengths that Route laid, on a wire of which no point moved, and that differ by no more than the
                // piece has to spare are no change: it reaches as it was cut.
                if landed.is_empty()
                    && reach.moved.is_empty()
                    && laid_alike(cabinet.spare(), b.length, a.length)
                {
                    changes.retain(|c| !matches!(c, ReworkChange::Length(..)));
                }
                let own = changes.iter().map(action_of).min();
                let action = reach.action(ReworkAction::Replace, own)?;
                let mut reasons = reach.moved;
                reasons.extend(self::reasons(&states, b, a, &changes));
                reasons.extend(reach.why);
                // A replaced wire is cut new: no end of it stays and nothing goes along, both ends are made and
                // marked anew (as the labels of the change print both its markers).
                if action == ReworkAction::Replace {
                    for c in &mut changes {
                        if let ReworkChange::End(m) = c {
                            m.stays = None;
                            m.made = None;
                            m.marker = false;
                            m.anew = true;
                        }
                    }
                }
                Some(ReworkItem {
                    reasons,
                    changes,
                    remarked,
                    ..wire(action, a)
                })
            }
            (None, None) => None,
        })
        .collect();
    items.extend(label_work(&cabinet, base, now));
    part_work(&cabinet, base, now, &points, &mut items);
    reconnects(&cabinet, base, now, &points, &after, &mut items);
    items.extend(moved::plug_work(&cabinet, base, now));
    moved::bus_work(&cabinet, base, now, &points, &mut items);
    items.extend(tube_work(&cabinet, base, now, &points));
    let (work, drilled) = cabinet.work();
    items.extend(work);
    items.extend(settings::setting_work(base, now));
    // Stable: within an action the order of `wire_changes`, each state's numbering order, then the labels' order.
    items.sort_by_key(|i| (i.action.step(), i.action));
    cabinet.wait(&mut items, &drilled);
    items
}

/// Whether `d` stands in both states and is fitted in one of them alone: its own row says it goes in or comes out.
fn goes(base: &Q, now: &Q, d: Id<Device>) -> bool {
    [base, now].iter().all(|q| q.devices().get(d).is_some())
        && crate::is_fitted(base, d) != crate::is_fitted(now, d)
}

/// The wires of the state `q`, one of `base` and `now`, that are work for the fitter: the laid ones, so that a device set
/// Not fitted has its wires pulled and one fitted again has them added, without the cores of a cable that goes in or
/// comes out, whose own row says so.
fn wired(q: &Q, base: &Q, now: &Q) -> Vec<WireRecord> {
    let of_cable = |r: &WireRecord| r.wire.core.and_then(|c| Some(q.conductors().get(c)?.cable));
    (q.get::<WireRecordSet>(()).iter())
        .filter(|r| r.laid() && !of_cable(r).is_some_and(|cable| goes(base, now, cable)))
        .cloned()
        .collect()
}

/// What the list between `base` and `now` says of each cabinet and face the release has no layout of ([`LeftOut`]).
pub(crate) fn left_out(base: &Q, now: &Q) -> Vec<Text> {
    (cabinet::left_out(base, now).iter())
        .map(|l| words::left_out(now, l))
        .collect()
}

/// The pairs of `wire_changes` with each wire gone and each new wire that are the same wire for the fitter joined into
/// one kept pair, in the new wire's place (see the module documentation): both numbered, the same size, colour and
/// wire part, and exactly one end on the same CP; where either carries a number of one's own, the same printed number
/// too. A new wire takes the first such wire gone, in the release's order.
fn same_wire<'a>(base: &Q, now: &Q, points: &Points, pairs: Vec<WirePair<'a>>) -> Vec<WirePair<'a>> {
    // A number of one's own names the wire; one the program gave is the next free one of its page, a wire drawn again
    // takes another (doc 08 §5.3), so it tells nothing of which wire it is.
    let own = |q: &Q, r: &WireRecord| {
        q.connections()
            .get(r.wire.id)
            .is_some_and(|c| matches!(c.number, ew_schema::NumberSpec::Frozen(_)))
    };
    let size = |r: &WireRecord| r.csa.as_ref().map(|p| p.value.clone());
    let colour = |r: &WireRecord| r.colour.as_ref().map(|p| p.value.clone());
    let one_end_kept = |b: &WireRecord, a: &WireRecord| {
        let kept = |e: &crate::wires::WireEnd| a.wire.ends.iter().any(|x| points.in_now(e.cp) == Some(x.cp));
        b.wire.ends.iter().filter(|e| kept(e)).count() == 1
    };
    let same = |b: &WireRecord, a: &WireRecord| {
        b.number.is_some()
            && a.number.is_some()
            && (b.number == a.number || !(own(base, b) || own(now, a)))
            && size(b) == size(a)
            && colour(b) == colour(a)
            && part_number(base, b.wire_part.as_ref())
                .is_none_or(|p| Some(p) == part_number(now, a.wire_part.as_ref()))
            && one_end_kept(b, a)
    };
    let mut gone: Vec<Option<&'a WireRecord>> = pairs
        .iter()
        .map(|p| match (p.before, p.after) {
            (Some(b), None) => Some(b),
            _ => None,
        })
        .collect();
    let mut out = Vec::with_capacity(pairs.len());
    for pair in pairs {
        match (pair.before, pair.after) {
            (None, Some(a)) => {
                let found = gone.iter_mut().find(|g| g.is_some_and(|b| same(b, a)));
                out.push(WirePair {
                    before: found.and_then(Option::take),
                    after: Some(a),
                });
            }
            (Some(_), None) => {}
            _ => out.push(pair),
        }
    }
    // The wires gone that no new wire took, in the release's order.
    out.extend(gone.into_iter().flatten().map(|b| WirePair {
        before: Some(b),
        after: None,
    }));
    out
}

/// Whether two lengths of a wire that Route laid differ by no more than `spare`; not where a person typed one.
fn laid_alike(spare: i128, was: WireLength, is: WireLength) -> bool {
    let laid = |l: WireLength| match l {
        WireLength::Routed { length, .. } | WireLength::Stale { length, .. } => Some(i128::from(length.0)),
        WireLength::Typed(_) | WireLength::WithCable(_) | WireLength::Missing | WireLength::NotLaid(_) => {
            None
        }
    };
    (laid(was).zip(laid(is))).is_some_and(|(was, is)| (is - was).abs() <= spare)
}

/// The two ends of the wire `r` of the state `q`, each with the device it lands on, written by `name`.
fn wire_ends(q: &Q, r: &WireRecord, name: &Naming) -> Vec<reach::End> {
    (r.wire.ends.iter())
        .map(|e| {
            let function = q.functions().get(e.cp.function);
            reach::End {
                device: function.and_then(|f| f.device),
                function: Some(e.cp.function),
                name: Text::bare(end_label(q, r, e.cp, name)),
            }
        })
        .collect()
}

/// The ends of every cable as it is now: those of its cores, and of the bus line it carries.
fn cable_ends(cabinet: &Cabinet<'_>) -> BTreeMap<Id<Device>, Vec<reach::End>> {
    let q = cabinet.now();
    let name = cabinet.names(q);
    let mut out: BTreeMap<Id<Device>, Vec<reach::End>> = BTreeMap::new();
    // A core that is not laid lands on neither end, so names none its cable must reach.
    for r in q.get::<WireRecordSet>(()).iter().filter(|r| r.laid()) {
        if let Some(core) = r.wire.core.and_then(|c| q.conductors().get(c)) {
            out.entry(core.cable).or_default().extend(wire_ends(q, r, &name));
        }
    }
    for b in moved::bus_cables(cabinet, q) {
        if let Some(cable) = b.cable {
            out.entry(cable).or_default().extend(moved::bus_ends(&b));
        }
    }
    out
}

/// The length of a cable as [`reach`](self::reach::reach) reads it: only one a person typed is known.
fn cable_length(q: &Q, cable: Id<Device>) -> reach::Length {
    match q
        .devices()
        .get(cable)
        .and_then(|d| Some(&d.aspects.cable.as_ref()?.length))
    {
        Some(LengthSource::Manual(n)) => reach::Length::Typed(*n),
        _ => reach::Length::Unknown,
    }
}

/// The same wire in the release and now, by ID: the matched pairs of [`rework`], [`same_wire`]'s joins among them, so
/// that what compares the two states by wire (a twin ferrule's partner) takes a wire drawn anew for the one it replaces.
struct Ids {
    /// The wire of now that is the release's wire.
    now: BTreeMap<Id<Connection>, Id<Connection>>,
    /// The wire of the release that is now's wire.
    base: BTreeMap<Id<Connection>, Id<Connection>>,
}

impl Ids {
    fn of(pairs: &[WirePair<'_>]) -> Ids {
        let kept: Vec<_> = pairs
            .iter()
            .filter_map(|p| Some((p.before?.wire.id, p.after?.wire.id)))
            .collect();
        Ids {
            now: kept.iter().copied().collect(),
            base: kept.iter().map(|(b, a)| (*a, *b)).collect(),
        }
    }

    /// The wire of now that is `w` of the release; `w` itself for a wire that is gone.
    fn now_of(&self, w: Id<Connection>) -> Id<Connection> {
        self.now.get(&w).copied().unwrap_or(w)
    }

    /// The wire of the release that is `w` of now; `w` itself for a new wire.
    fn base_of(&self, w: Id<Connection>) -> Id<Connection> {
        self.base.get(&w).copied().unwrap_or(w)
    }

    /// Whether an end's treatment of the release, `b`, is now's `a`: a twin ferrule by its partner, the same wire in
    /// both states.
    fn same_treatment(&self, b: EndTreatment, a: EndTreatment) -> bool {
        match (b, a) {
            (
                EndTreatment::TwinFerrule { csa: cb, partner: pb },
                EndTreatment::TwinFerrule { csa: ca, partner: pa },
            ) => cb == ca && pb.map(|p| self.now_of(p)) == pa,
            _ => b == a,
        }
    }
}

/// The labels of devices, terminals, strips and cables between the two states (doc 13 §3.5): one gone (Remove
/// device, Remove terminal, Remove cable), one new (Mount device, Add terminal, Add cable) or one that says another text
/// (Re-label), matched by set and target. The label of a device that stands in both states and is fitted in one of them
/// is in that device's row ([`part_work`]). A device without a part, an enclosure and a mounting plate have no label: they
/// go in and come out by their record ([`unlabelled`]), and so does a strip with its terminals, as one thing: Add
/// terminal and Remove terminal are of a strip that stands in both states. A device that stands in both states is neither mounted nor removed when it
/// gets or loses the part its label comes with: its parts changed ([`part_work`]). A plate of the door is a text at its
/// device: one that is new or gone with the device kept is a Re-label too, and one of a device that goes in or comes out
/// is that device's row. The markers of
/// wire and tube ends are the wires' and the tubes' (Re-mark, [`tube_work`]).
fn label_work(cabinet: &Cabinet<'_>, base: &Q, now: &Q) -> Vec<ReworkItem> {
    let (before, after) = (base.get::<LabelRows>(()), now.get::<LabelRows>(()));
    let kept = |l: &&LabelRecord| {
        matches!(
            l.set,
            LabelSet::TerminalMarkers
                | LabelSet::StripMarkers
                | LabelSet::CableMarkers
                | LabelSet::DeviceLabels
                | LabelSet::Plates
        ) && !l.target.device().is_some_and(|d| goes(base, now, d))
    };
    let key = |l: &LabelRecord| (l.set, l.target.clone());
    let find = |rows: &[LabelRecord], l: &LabelRecord| rows.iter().find(|x| key(x) == key(l)).cloned();
    // Whether the device of the label `l` stands in the state `q` too.
    let stands = |q: &Q, l: &LabelRecord| l.target.device().is_some_and(|d| q.devices().get(d).is_some());
    // A device that goes in or comes out says where, in the state it stands in.
    let item = |action, l: &LabelRecord, changes| {
        let mut item = ReworkItem::new(action, ReworkSubject::Label(l.set, l.target.clone()), changes);
        match (action, l.target.device()) {
            (ReworkAction::RemoveDevice, Some(d)) => {
                item.places = crate::layout::device_places(base, d);
                if let Some(seat) = moved::seat_words(cabinet, base, d).filter(|_| item.places.is_empty()) {
                    item.changes.push(ReworkChange::Seat(Some(seat), None));
                }
            }
            (_, Some(d)) => cabinet.goes_in(action, d, &mut item),
            _ => {}
        }
        item
    };
    let (stood, stand) = (strips(base), strips(now));
    // A terminal goes in or comes out with its strip where that does: the strip's row says so.
    let with_strip = |q: &Q, other: &BTreeSet<Id<Device>>, l: &LabelRecord| {
        (l.target.device().and_then(|d| q.devices().get(d)))
            .and_then(|d| d.aspects.terminal.as_ref())
            .is_some_and(|t| !other.contains(&t.strip))
    };
    let mut out = Vec::new();
    for b in before.iter().filter(kept) {
        let action = match b.set {
            LabelSet::DeviceLabels if stands(now, b) => continue,
            LabelSet::DeviceLabels => ReworkAction::RemoveDevice,
            LabelSet::TerminalMarkers if with_strip(base, &stand, b) => continue,
            LabelSet::TerminalMarkers => ReworkAction::RemoveTerminal,
            LabelSet::CableMarkers => ReworkAction::RemoveCable,
            LabelSet::Plates => {
                if stands(now, b) && find(&after, b).is_none() {
                    let gone = ReworkChange::Plate(b.lines.clone(), Vec::new());
                    out.push(item(ReworkAction::Relabel, b, vec![gone]));
                }
                continue;
            }
            _ => continue,
        };
        if find(&after, b).is_none() {
            out.push(item(action, b, Vec::new()));
        }
    }
    for a in after.iter().filter(kept) {
        match find(&before, a) {
            None => {
                let action = match a.set {
                    LabelSet::DeviceLabels if stands(base, a) => continue,
                    LabelSet::DeviceLabels => ReworkAction::MountDevice,
                    LabelSet::TerminalMarkers if with_strip(now, &stood, a) => continue,
                    LabelSet::TerminalMarkers => ReworkAction::AddTerminal,
                    LabelSet::CableMarkers => ReworkAction::AddCable,
                    LabelSet::Plates => {
                        if stands(base, a) {
                            let new = ReworkChange::Plate(Vec::new(), a.lines.clone());
                            out.push(item(ReworkAction::Relabel, a, vec![new]));
                        }
                        continue;
                    }
                    _ => continue,
                };
                out.push(item(action, a, Vec::new()));
            }
            Some(b) if b.lines != a.lines => {
                let (was, is) = texts_of((&b.lines, &b.said), (&a.lines, &a.said));
                let change = if a.set == LabelSet::Plates {
                    ReworkChange::Plate(was, is)
                } else {
                    ReworkChange::Relabel(was, is)
                };
                out.push(item(ReworkAction::Relabel, a, vec![change]));
            }
            Some(_) => {}
        }
    }
    for d in unlabelled(base, &before)
        .into_iter()
        .filter(|d| now.devices().get(*d).is_none())
    {
        let mut item = ReworkItem::new(ReworkAction::RemoveDevice, ReworkSubject::Device(d), Vec::new());
        item.places = crate::layout::device_places(base, d);
        out.push(item);
    }
    for d in unlabelled(now, &after)
        .into_iter()
        .filter(|d| base.devices().get(*d).is_none())
    {
        let mut item = ReworkItem::new(ReworkAction::MountDevice, ReworkSubject::Device(d), Vec::new());
        cabinet.goes_in(ReworkAction::MountDevice, d, &mut item);
        out.push(item);
    }
    let by_tag = |q: &Q, mut strips: Vec<Id<Device>>| {
        strips.sort_by_cached_key(|s| (ew_mltext::natural_key(&crate::short_tag(q, *s)), *s));
        strips
    };
    for s in by_tag(base, stood.difference(&stand).copied().collect()) {
        let action = ReworkAction::RemoveDevice;
        let mut item = ReworkItem::new(action, ReworkSubject::Device(s), Vec::new());
        item.places = crate::layout::device_places(base, s);
        (item.changes).extend(
            words::strip(base, s)
                .into_iter()
                .map(|t| ReworkChange::Layout(action, t)),
        );
        out.push(item);
    }
    for s in by_tag(now, stand.difference(&stood).copied().collect()) {
        let action = ReworkAction::MountDevice;
        let mut item = ReworkItem::new(action, ReworkSubject::Device(s), Vec::new());
        cabinet.mount(s, &mut item);
        (item.changes).extend(
            words::strip(now, s)
                .into_iter()
                .map(|t| ReworkChange::Layout(action, t)),
        );
        out.push(item);
    }
    out
}

/// The fitted strips of a state that hold a terminal: what stands on a rail as one thing.
fn strips(q: &Q) -> BTreeSet<Id<Device>> {
    let mut out: BTreeSet<Id<Device>> = (q.devices().iter())
        .filter_map(|(_, d)| Some(d.aspects.terminal.as_ref()?.strip))
        .collect();
    out.retain(|s| crate::is_fitted(q, *s));
    out
}

/// The devices of a state that a fitter mounts and that have no label among `labels`: one without a part
/// ([`crate::lacks_part`]), an enclosure and a mounting plate, in the order of their tags.
fn unlabelled(q: &Q, labels: &[LabelRecord]) -> Vec<Id<Device>> {
    let labelled: BTreeSet<Id<Device>> = labels.iter().filter_map(|l| l.target.device()).collect();
    let mut out: Vec<(ew_mltext::NaturalKey, Id<Device>)> = (q.devices().iter())
        .filter(|(d, x)| {
            !labelled.contains(d)
                && crate::is_fitted(q, *d)
                && x.aspects.terminal.is_none()
                && x.aspects.cable.is_none()
                && (crate::lacks_part(q, *d) || cabinet::is_metal(q, *d))
        })
        .map(|(d, _)| (crate::short_tag(q, d), d))
        .filter(|(tag, _)| !tag.is_empty())
        .map(|(tag, d)| (ew_mltext::natural_key(&tag), d))
        .collect();
    out.sort();
    out.into_iter().map(|(_, d)| d).collect()
}

/// The texts of a marker or a label before and after, each whole, from its printed lines and what they say
/// ([`crate::marking::said`]); the lines where only their breaks differ.
fn texts_of(
    (lines_b, said_b): (&[String], &[String]),
    (lines_a, said_a): (&[String], &[String]),
) -> (Vec<String>, Vec<String>) {
    if said_b == said_a {
        (lines_b.to_vec(), lines_a.to_vec())
    } else {
        (said_b.to_vec(), said_a.to_vec())
    }
}

/// The action a change asks for.
fn action_of(change: &ReworkChange) -> ReworkAction {
    match change {
        ReworkChange::Core(Some(_), Some(_)) => ReworkAction::ChangeCore,
        ReworkChange::Size(..)
        | ReworkChange::Colour(..)
        | ReworkChange::WirePart(..)
        | ReworkChange::Core(..) => ReworkAction::Replace,
        ReworkChange::End(..) | ReworkChange::BusEnd(..) => ReworkAction::MoveEnd,
        ReworkChange::RemakeEnd(..) | ReworkChange::BusPlug(..) => ReworkAction::RemakeEnd,
        ReworkChange::Location(..) | ReworkChange::Seat(..) => ReworkAction::MoveDevice,
        ReworkChange::Plug(Some(_), Some(_)) => ReworkAction::MovePlug,
        ReworkChange::Plug(Some(_), None) => ReworkAction::Unplug,
        ReworkChange::Plug(None, _) => ReworkAction::PlugIn,
        ReworkChange::BusBetween(..) => ReworkAction::AddBus,
        ReworkChange::Remark(..) => ReworkAction::Remark,
        ReworkChange::Relabel(..) | ReworkChange::Plate(..) => ReworkAction::Relabel,
        ReworkChange::Length(..) => ReworkAction::CheckLength,
        ReworkChange::Part(..)
        | ReworkChange::Closure(..)
        | ReworkChange::Fit(..)
        | ReworkChange::TakeOff(..)
        | ReworkChange::FitBridge(..)
        | ReworkChange::TakeOffBridge(..) => ReworkAction::ChangeParts,
        ReworkChange::Tube(..) => ReworkAction::ReplaceTube,
        ReworkChange::TubeEnd { .. } => ReworkAction::MoveEnd,
        ReworkChange::Fitting(..) => ReworkAction::RemakeEnd,
        ReworkChange::TubeRemark(..) => ReworkAction::Remark,
        ReworkChange::Layout(action, _) => *action,
    }
}

/// What a device holds that a fitter mounts, by its part lines ([`DevicePartLines`]): the pieces of each part, the part
/// of the device's own among them. A length to cut is no piece: a cable counts one of its part, and what is sold by the
/// metre (rails, ducts, tubes, a profile) is not counted. A fitting and a tee are the tube's whose end they take
/// ([`tube_work`]), a plug the bus cable's ([`moved::bus_work`]) and a closure its port's ([`moved::closure_changes`]),
/// and a bridge is told by the terminals it joins.
#[derive(Default)]
struct Fitted {
    /// The part of the device's own.
    own: Option<PartKey>,
    /// The pieces of every part.
    pieces: BTreeMap<PartKey, Dec3>,
    /// The numbers of a cable's glands.
    glands: BTreeSet<String>,
    /// The strip's bridges: the terminals each joins with the level it is at on each, and its part.
    bridges: BTreeMap<Vec<(Id<Device>, u8)>, Option<PartKey>>,
}

/// A part as two states are compared by it: what it prints (its number) and its manufacturer.
type PartKey = (String, String);

/// What the part use `part` is called on a row: its number, else (a placeholder, a part without a number) its type
/// designation; `None` for a part nothing names.
fn part_name(q: &Q, part: &PartRef) -> Option<String> {
    let copy = crate::printed_part(q, part)?;
    let number = copy.item.part_number.as_str();
    Some(if number.is_empty() || copy.item.is_placeholder() {
        copy.item.type_designation.as_ref()?.as_str().to_owned()
    } else {
        number.to_owned()
    })
}

/// The part use `part` of the state `q` as the two states are compared by it. The manufacturer goes by the name the
/// project gives it now (`now`), so that one with another name is the same manufacturer.
fn part_key(q: &Q, now: &Q, part: &PartRef) -> Option<PartKey> {
    let maker = &crate::printed_part(q, part)?.item.manufacturer;
    let named_by = if crate::manufacturer_copy(now, maker).is_some() {
        now
    } else {
        q
    };
    Some((part_name(q, part)?, crate::manufacturer_name(named_by, maker)))
}

impl Fitted {
    fn of(q: &Q, now: &Q, device: Id<Device>) -> Fitted {
        let mut out = Fitted::default();
        let own = q
            .devices()
            .get(device)
            .and_then(|d| d.own_part().map(|u| u.part.clone()));
        for l in q.get::<DevicePartLines>(device).iter() {
            if matches!(
                l.source,
                LineSource::Tube
                    | LineSource::Fitting
                    | LineSource::Carrier
                    | LineSource::Bridge
                    | LineSource::Plug
                    | LineSource::Closure
                    | LineSource::AssemblyConfig
            ) {
                continue;
            }
            let mut part = PartRef::new(l.part);
            part.variant = l.variant.clone();
            let Some(key) = part_key(q, now, &part) else {
                continue;
            };
            let by_metre = (q.parts().get(l.part)).is_some_and(|c| c.item.unit == OrderUnit::Metre);
            let is_own = l.is_own() && own.as_ref().is_some_and(|o| *o == part);
            if by_metre && !is_own {
                continue;
            }
            if l.source == LineSource::Gland {
                out.glands.insert(key.0.clone());
            }
            let qty = if by_metre { Dec3::ONE } else { l.qty };
            let sum = out.pieces.entry(key.clone()).or_insert(Dec3::ZERO);
            *sum = Dec3(sum.0.saturating_add(qty.0));
            if is_own {
                out.own = Some(key);
            }
        }
        for b in q.get::<StripBridges>(device).iter() {
            let part = b.part.as_ref().and_then(|p| part_key(q, now, p));
            let at = |t: &Id<Device>| (*t, b.levels.get(t).copied().unwrap_or(1));
            out.bridges.insert(b.terminals.iter().map(at).collect(), part);
        }
        out
    }
}

/// What goes in with the new device `d`: its own part, a cable's type after it where the number does not say it, then
/// each other piece, each with its count where that is not one. `None` for a device without a part.
fn parts_of_new(q: &Q, d: Id<Device>) -> Option<Text> {
    let Fitted { own, pieces, .. } = Fitted::of(q, q, d);
    let mut out: Vec<Text> = Vec::new();
    let number = |(key, n): (&PartKey, &Dec3)| {
        if *n == Dec3::ONE {
            Text::bare(key.0.clone())
        } else {
            text!("rework-parts-of", TextArg::Measured(n.to_string()), key.0.clone())
        }
    };
    out.extend(own.as_ref().and_then(|k| pieces.get_key_value(k)).map(number));
    if q.devices().get(d).is_some_and(|x| x.aspects.cable.is_some()) {
        let kind = crate::cable_type(q, d);
        let said = own.as_ref().is_some_and(|k| k.0 == kind);
        out.extend((!said && !kind.is_empty()).then(|| Text::bare(kind)));
    }
    out.extend(pieces.iter().filter(|(k, _)| own.as_ref() != Some(k)).map(number));
    (!out.is_empty()).then(|| words::joined(out, ", "))
}

/// The parts of the devices that stand in both states (doc 13 §3.5): another part of the device's own (Replace device,
/// Replace terminal, Replace cable, with what its label says now), another place (Move device, [`Cabinet::moves`]), a part
/// of its own it got or lost, other parts beside it or a port closed another way (Change parts), a device now not fitted
/// (Remove device) or fitted again (Mount device), and a cable whose typed length changed (Check length). Appended to
/// `items`, from which a replaced device's Re-label goes into its row.
fn part_work(cabinet: &Cabinet<'_>, base: &Q, now: &Q, points: &Points, items: &mut Vec<ReworkItem>) {
    let mut devices: Vec<(ew_mltext::NaturalKey, Id<Device>)> = now
        .devices()
        .ids()
        .filter(|d| base.devices().get(*d).is_some())
        .map(|d| (ew_mltext::natural_key(&crate::short_tag(now, d)), d))
        .collect();
    devices.sort();
    let (cables, stood, stand) = (cable_ends(cabinet), strips(base), strips(now));
    for (_, d) in devices {
        // A strip that is fitted now, or holds its first terminals, goes in, and the other way round it comes out
        // ([`label_work`]).
        if stood.contains(&d) != stand.contains(&d) {
            continue;
        }
        let (Some(was), Some(is)) = (base.devices().get(d).cloned(), now.devices().get(d).cloned()) else {
            continue;
        };
        use ReworkAction as A;
        let row = |action, changes, places| ReworkItem {
            places,
            ..ReworkItem::new(action, ReworkSubject::Device(d), changes)
        };
        // Whether it has a row where it goes in or comes out: a terminal goes with its strip where that does.
        let has_row = |q: &Q, x: &Device, other: &BTreeSet<Id<Device>>| match &x.aspects.terminal {
            Some(t) => other.contains(&t.strip),
            None => x.aspects.cable.is_some() || !x.parts.is_empty() || crate::lacks_part(q, d),
        };
        let [remove, mount, replace] = if is.aspects.terminal.is_some() {
            [A::RemoveTerminal, A::AddTerminal, A::ReplaceTerminal]
        } else if is.aspects.cable.is_some() {
            [A::RemoveCable, A::AddCable, A::ReplaceCable]
        } else {
            [A::RemoveDevice, A::MountDevice, A::ReplaceDevice]
        };
        match (crate::is_fitted(base, d), crate::is_fitted(now, d)) {
            (true, true) => {}
            (true, false) => {
                if has_row(base, &was, &stand) {
                    items.push(row(remove, Vec::new(), crate::layout::device_places(base, d)));
                }
                continue;
            }
            (false, true) => {
                if has_row(now, &is, &stood) {
                    let mut item = row(mount, Vec::new(), Vec::new());
                    cabinet.goes_in(mount, d, &mut item);
                    items.push(item);
                }
                continue;
            }
            // Not fitted in either state: nothing of it is there.
            (false, false) => continue,
        }
        let (mut b, mut a) = (Fitted::of(base, now, d), Fitted::of(now, now, d));
        let mut changes = Vec::new();
        let mut replaced = false;
        if b.own != a.own && b.pieces != a.pieces {
            for f in [&mut b, &mut a] {
                if let Some(own) = &f.own {
                    f.pieces.remove(own);
                }
            }
            replaced = b.own.is_some() && a.own.is_some();
            // Two makers' parts of one number are told apart by their makers.
            let one_number = matches!((&b.own, &a.own), (Some(x), Some(y)) if x.0 == y.0);
            let name = |k: &Option<PartKey>| {
                k.as_ref().map(|(number, maker)| {
                    if one_number && !maker.is_empty() {
                        format!("{maker} {number}")
                    } else {
                        number.clone()
                    }
                })
            };
            changes.push(ReworkChange::Part(name(&b.own), name(&a.own)));
        }
        changes.extend(cabinet.moves(d, points));
        changes.extend(moved::closure_changes(cabinet, base, now, points, d));
        let keys: BTreeSet<&PartKey> = b.pieces.keys().chain(a.pieces.keys()).collect();
        for k in keys {
            let n = |f: &Fitted| f.pieces.get(k).map_or(0, |q| q.0);
            let more = n(&a).saturating_sub(n(&b));
            if more > 0 {
                changes.push(ReworkChange::Fit(Dec3(more), k.0.clone()));
            } else if more < 0 {
                changes.push(ReworkChange::TakeOff(Dec3(more.saturating_neg()), k.0.clone()));
            }
        }
        for (from, to, off) in [(&b, &a, true), (&a, &b, false)] {
            for (terminals, part) in &from.bridges {
                if to.bridges.get(terminals) == Some(part) {
                    continue;
                }
                let q = if off { base } else { now };
                let joined = (terminals.iter())
                    .map(|(t, level)| crate::strip_bridges::designation_at(q, *t, Some(*level)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let part = part.as_ref().map(|k| k.0.clone());
                changes.push(if off {
                    ReworkChange::TakeOffBridge(joined, part)
                } else {
                    ReworkChange::FitBridge(joined, part)
                });
            }
        }
        // A cable whose length a person typed is cut to another one.
        let typed = |x: &Device| match x.aspects.cable.as_ref().map(|c| &c.length) {
            Some(LengthSource::Manual(n)) => Some(*n),
            _ => None,
        };
        if let (Some(x), Some(y)) = (typed(&was), typed(&is))
            && x != y
        {
            changes.push(ReworkChange::Length(WireLength::Typed(x), WireLength::Typed(y)));
        }
        // A cable at something that moved must be shown to reach, once for all its cores.
        let reach = reach(
            cabinet,
            &Run {
                of: LengthOf::Cable,
                ends: cables.get(&d).map_or(&[], Vec::as_slice),
                landed: &[],
                way: None,
                was: cable_length(base, d),
                is: cable_length(now, d),
            },
        );
        let own = changes.iter().map(action_of).min();
        let Some(first) = reach.action(replace, own) else {
            continue;
        };
        let action = match first {
            _ if replaced => replace,
            A::MoveDevice if is.aspects.terminal.is_some() => A::MoveTerminal,
            first => first,
        };
        // A replaced device's new text is a change of its row (the first action that applies lists every change).
        if replaced {
            if cabinet::bears_things(now, d) {
                changes.push(ReworkChange::Layout(action, text!("rework-goes-over")));
            }
            // A cable's gland is opened for it and closed again, unless it is exchanged too, which its own change says.
            for gland in b.glands.intersection(&a.glands) {
                changes.push(ReworkChange::Layout(
                    action,
                    text!("rework-gland-again", gland.clone()),
                ));
            }
            items.retain(|i| {
                let own = i.action == A::Relabel
                    && matches!(&i.subject, ReworkSubject::Label(set, t)
                        if *set != LabelSet::Plates && t.device() == Some(d));
                if own {
                    changes.extend(i.changes.iter().cloned());
                }
                !own
            });
        }
        let mut item = row(action, changes, Vec::new());
        item.reasons = reach.moved;
        item.reasons.extend(reach.why);
        items.push(item);
    }
}

/// The ends of kept wires at the devices and terminals that `items` exchanges, and at the contacts of an added block that
/// another part takes the place of, one row each: the wire stays, but the end comes off the old device or block and goes
/// back on the new one. None where a row says so already: a new or replaced wire, a
/// core of a cable that is replaced, an end that lands there now or is made anew. A clamp that the new device names
/// another way is named as the release had it too. The tubes and bus cables that stay have no row
/// ([`NotListed::Staying`]).
fn reconnects(
    cabinet: &Cabinet<'_>,
    base: &Q,
    now: &Q,
    points: &Points,
    after: &[WireRecord],
    items: &mut Vec<ReworkItem>,
) {
    use ReworkAction as A;
    let of = |actions: &[A]| -> BTreeSet<Id<Device>> {
        (items.iter().filter(|i| actions.contains(&i.action)))
            .filter_map(|i| match i.subject {
                ReworkSubject::Device(d) => Some(d),
                _ => None,
            })
            .collect()
    };
    let (exchanged, cables) = (
        of(&[A::ReplaceDevice, A::ReplaceTerminal]),
        of(&[A::ReplaceCable]),
    );
    // Whether another part stands where the added part `n` of the device `d` stood.
    let block_replaced = |d: Id<Device>, n: u16| {
        let part = |q: &Q| {
            let device = q.devices().get(d)?;
            let used = device.parts.iter().find(|u| u.added == Some(n))?;
            part_key(q, now, &used.part)
        };
        matches!((part(base), part(now)), (Some(b), Some(a)) if b != a)
    };
    // The wires cut new, and the ends whose own row has them loose.
    let (mut cut, mut loose) = (BTreeSet::new(), BTreeSet::new());
    for i in items.iter() {
        let ReworkSubject::Wire(w) = &i.subject else {
            continue;
        };
        if matches!(i.action, A::Add | A::Replace | A::ChangeCore) {
            cut.insert(w.wire.id);
        }
        for c in &i.changes {
            if let ReworkChange::End(MovedEnd { to: at, .. }) | ReworkChange::RemakeEnd(at, ..) = c {
                loose.insert((w.wire.id, at.clone()));
            }
        }
    }
    let (names_before, names_now) = (cabinet.names(base), cabinet.names(now));
    let mut rows = Vec::new();
    for w in after.iter().filter(|w| !cut.contains(&w.wire.id)) {
        let core_of = w.wire.core.and_then(|c| Some(now.conductors().get(c)?.cable));
        if core_of.is_some_and(|c| cables.contains(&c)) {
            continue;
        }
        for end in &w.wire.ends {
            let comes_off = now.functions().get(end.cp.function).is_some_and(|f| {
                f.device
                    .is_some_and(|d| exchanged.contains(&d) || f.added.is_some_and(|n| block_replaced(d, n)))
            });
            let at = end_label(now, w, end.cp, &names_now);
            if comes_off && !loose.contains(&(w.wire.id, at.clone())) {
                let label = |q: &Q, cp: CpRef, names: &Naming| {
                    let l = cp_label_with(q, cp, names);
                    if end.kind == EndKind::External {
                        format!("ext. {l}")
                    } else {
                        l
                    }
                };
                // Another clamp by its short tag: the same clamp in another location is no other one.
                let short_now = label(now, end.cp, &crate::short_names(now));
                let renamed = points
                    .in_base(end.cp)
                    .filter(|was| label(base, *was, &crate::short_names(base)) != short_now);
                let words = if let Some(was) = renamed {
                    text!("rework-reconnect-from", label(base, was, &names_before), at)
                } else {
                    text!("rework-reconnect-at", at)
                };
                let says = ReworkChange::Layout(A::Reconnect, words);
                rows.push(ReworkItem::new(
                    A::Reconnect,
                    ReworkSubject::Wire(Box::new(w.clone())),
                    vec![says],
                ));
            }
        }
    }
    items.extend(rows);
}

/// The part number of the fitting at a tube's end, at a junction its tee's; `None` without one.
pub fn tube_end_part(q: &Q, end: &TubeEnd) -> Option<String> {
    let part = match end.at {
        EndpointKey::Junction(j) => q.junctions().get(j).and_then(|x| x.fitting.clone()),
        EndpointKey::Cp(..) => end.fitting.map(PartRef::new),
    };
    part.and_then(|p| part_name(q, &p))
}

/// The size, the material and the colour of a tube: "PU 6×4 BU".
fn tube_spec(q: &Q, t: &TubeRow) -> String {
    let p = &t.props;
    crate::tube_spec_text(
        q,
        &TubeSpec {
            od: p.od.as_ref().map(|v| v.value),
            id: p.id.as_ref().map(|v| v.value),
            material: p.material.as_ref().map(|v| v.value.clone()),
            colour: p.colour.as_ref().map(|v| v.value.clone()),
            ..TubeSpec::default()
        },
    )
}

/// The number of a tube's part.
fn tube_part(q: &Q, t: &TubeRow) -> Option<String> {
    (t.props.part.as_ref()).and_then(|v| part_name(q, &PartRef::new(v.value)))
}

/// What a tube is, as a row names it: "PU 6×4 BU" with its part's number behind it; `None` where nothing is said of it.
fn tube_kind(q: &Q, t: &TubeRow) -> Option<Text> {
    let part = tube_part(q, t);
    let words: Vec<TextArg> = (Some(tube_spec(q, t))
        .filter(|s| !s.is_empty())
        .map(TextArg::Measured))
    .into_iter()
    .chain(part.map(TextArg::Plain))
    .collect();
    let between = || Text::bare(", ");
    (!words.is_empty()).then(|| Text::bare(List::new(words, between(), between())))
}

/// The lines a marker prints and what they say, each text whole ([`crate::marking::said`]).
type PrintedAndSaid = (Vec<String>, Vec<String>);

/// The tubes between the two states (doc 13 §3.5), matched as the wires are (by ID, else by their two ends): one gone
/// (Pull tube), one new (Add tube), and a kept one that is another tube (Replace tube), whose end goes to another port
/// (Move end), takes another fitting (Re-make end), whose typed length changed (Check length) or whose marker says
/// another text (Re-mark), or that must be shown to reach ([`reach`](self::reach::reach)). An estimate of a length is no
/// work: nobody cut the tube to it.
fn tube_work(cabinet: &Cabinet<'_>, base: &Q, now: &Q, points: &Points) -> Vec<ReworkItem> {
    let (before, after) = (base.get::<TubeRows>(()), now.get::<TubeRows>(()));
    let markers = |q: &Q| -> BTreeMap<(Id<Connection>, u8), PrintedAndSaid> {
        q.get::<LabelRows>(())
            .iter()
            .filter_map(|l| match l.target {
                LabelTarget::TubeEnd(t, i) => Some(((t, i), (l.lines.clone(), l.said.clone()))),
                _ => None,
            })
            .collect()
    };
    let (markers_before, markers_now) = (markers(base), markers(now));
    let row = |action, t: &TubeRow, changes| ReworkItem {
        action,
        subject: ReworkSubject::Tube(Box::new(t.clone())),
        changes,
        reasons: Vec::new(),
        places: Vec::new(),
        remarked: Vec::new(),
    };
    let typed = |t: &TubeRow| match t.length {
        TubeLength::Typed(n) => Some(n),
        _ => None,
    };
    let (names_before, names_now) = (cabinet.names(base), cabinet.names(now));
    let end_now = |e: &TubeEnd| Text::bare(e.arg(now, &names_now));
    let tube_ends = |t: &TubeRow, before: bool| {
        let mut ends = [points.key(t.from.at, before), points.key(t.to.at, before)];
        ends.sort();
        ends
    };
    let same = |b: EndpointKey, a: EndpointKey| points.key(b, true) == points.key(a, false);
    let mut out = Vec::new();
    for pair in matched(
        &before,
        &after,
        |t| t.id,
        |t| tube_ends(t, true),
        |t| tube_ends(t, false),
    ) {
        let (b, a) = match (pair.before, pair.after) {
            (Some(b), Some(a)) => (b, a),
            (Some(b), None) => {
                let kind = tube_kind(base, b).map(|k| ReworkChange::Tube(Some(k), None));
                out.push(row(ReworkAction::PullTube, b, kind.into_iter().collect()));
                continue;
            }
            (None, Some(a)) => {
                let kind = tube_kind(now, a).map(|k| ReworkChange::Tube(None, Some(k)));
                out.push(row(ReworkAction::AddTube, a, kind.into_iter().collect()));
                continue;
            }
            (None, None) => continue,
        };
        let mut changes = Vec::new();
        let (kind_b, kind_a) = (tube_kind(base, b), tube_kind(now, a));
        // The same tube whose part the release did not name is no work ([`NotListed::PartNamed`]).
        let only_named = tube_part(base, b).is_none() && tube_spec(base, b) == tube_spec(now, a);
        if kind_b != kind_a && !only_named {
            changes.push(ReworkChange::Tube(kind_b, kind_a));
        }
        // An end is compared with the release's end at the same place of the tube, else by the pairing that keeps one.
        let turned = same(b.to.at, a.from.at) || same(b.from.at, a.to.at);
        let at = |i: usize| if turned { 1 - i } else { i };
        let (ends_b, ends_a) = ([&b.from, &b.to], [&a.from, &a.to]);
        let mut remarked = Vec::new();
        let mut landed = Vec::new();
        let mut later = Vec::new();
        for (i, ea) in ends_a.into_iter().enumerate() {
            let eb = ends_b[at(i)];
            if !same(eb.at, ea.at) {
                landed.push(end_now(ea));
                changes.push(ReworkChange::TubeEnd {
                    from: Text::bare(eb.arg(base, &names_before)),
                    to: end_now(ea),
                });
            }
            let (fit_b, fit_a) = (tube_end_part(base, eb), tube_end_part(now, ea));
            if fit_b != fit_a {
                later.push(ReworkChange::Fitting(end_now(ea), fit_b, fit_a));
            }
            let index = |i: usize| u8::try_from(i).unwrap_or(0);
            let marker = |m: &BTreeMap<_, (Vec<String>, Vec<String>)>, t: &TubeRow, i: usize| {
                m.get(&(t.id, index(i))).cloned().unwrap_or_default()
            };
            let (was, is) = (marker(&markers_before, b, at(i)), marker(&markers_now, a, i));
            if was.0 != is.0 {
                let (was, is) = texts_of((&was.0, &was.1), (&is.0, &is.1));
                later.push(ReworkChange::TubeRemark(end_now(ea), was, is));
                remarked.push(index(i));
            }
        }
        changes.extend(later);
        let lengths = typed(b).zip(typed(a));
        if let Some((x, y)) = lengths.filter(|(x, y)| x != y) {
            changes.push(ReworkChange::Length(WireLength::Typed(x), WireLength::Typed(y)));
        }
        let reach = reach(
            cabinet,
            &Run {
                of: LengthOf::Tube,
                ends: &ends_a.map(|e| reach::End::at(e.at, e.device, end_now(e))),
                landed: &landed,
                way: None,
                was: b.length.into(),
                is: a.length.into(),
            },
        );
        let own = changes.iter().map(action_of).min();
        let Some(action) = reach.action(ReworkAction::ReplaceTube, own) else {
            continue;
        };
        let mut item = row(action, a, changes);
        // A tube that is laid anew for another reason reaches.
        if action != ReworkAction::ReplaceTube || reach.is_short() {
            item.reasons = reach.moved;
            item.reasons.extend(reach.why);
        }
        item.remarked = remarked;
        out.push(item);
    }
    out
}

/// The printed numbers of a state's wires, by wire ID: what a twin ferrule names its partner by.
type Numbers = BTreeMap<Id<Connection>, Option<String>>;

/// What changed on a kept wire, `b` in the release and `a` now; the values, never
/// their sources. With them the ends of `a` (0 From, 1 To) whose marker says another text ([`ReworkItem::remarked`]).
/// A twin ferrule's partner is compared as the same wire in both states ([`Ids`]).
fn changes(s: &Pair, b: &WireRecord, a: &WireRecord) -> (Vec<ReworkChange>, Vec<u8>) {
    let (base, now, ids) = (s.base.q, s.now.q, &s.ids);
    let mut out = Vec::new();
    let (core_b, core_a) = (
        moved::core_of(base, &b.wire, s.base.name),
        moved::core_of(now, &a.wire, s.now.name),
    );
    if core_b.as_ref().map(|c| &c.0) != core_a.as_ref().map(|c| &c.0) {
        out.push(ReworkChange::Core(core_b.map(|c| c.1), core_a.map(|c| c.1)));
    }
    let size = |r: &WireRecord| r.csa.as_ref().map(|p| p.value.clone());
    let (size_b, size_a) = (size(b), size(a));
    if size_b != size_a {
        out.push(ReworkChange::Size(size_b, size_a));
    }
    let colour = |r: &WireRecord| r.colour.as_ref().map(|p| p.value.clone());
    let (colour_b, colour_a) = (colour(b), colour(a));
    if colour_b != colour_a {
        out.push(ReworkChange::Colour(colour_b, colour_a));
    }
    let (part_b, part_a) = (
        part_number(base, b.wire_part.as_ref()),
        part_number(now, a.wire_part.as_ref()),
    );
    // The same wire whose part the release did not name is no work ([`NotListed::PartNamed`]).
    let only_named = part_b.is_none() && out.is_empty();
    if part_b != part_a && !only_named {
        out.push(ReworkChange::WirePart(part_b, part_a));
    }
    // An end is compared with the release's end at the same place of the wire, From with From: orientation follows
    // the page order, so a moved end can turn a wire round; it is compared by whichever pairing keeps an end.
    let same = |b: CpRef, a: CpRef| s.points.in_now(b) == Some(a);
    let [b0, b1] = b.wire.ends.map(|e| e.cp);
    let [a0, a1] = a.wire.ends.map(|e| e.cp);
    let pairs = if same(b1, a0) || same(b0, a1) {
        [(1usize, 0usize), (0, 1)]
    } else {
        [(0, 0), (1, 1)]
    };
    let lines = |e: &EndRecord| match &e.marker {
        crate::marking::MarkerText::Lines(l) => l.clone(),
        crate::marking::MarkerText::NotMarked(_) => Vec::new(),
    };
    // Whether an end is made as it was: its treatment (a twin ferrule by its partner wire, not by the partner's number)
    // and its part.
    let same_made = |eb: &EndRecord, ea: &EndRecord| {
        ids.same_treatment(eb.treatment, ea.treatment)
            && part_number(base, eb.part.map(PartRef::new).as_ref())
                == part_number(now, ea.part.map(PartRef::new).as_ref())
    };
    for (k, (ib, ia)) in pairs.into_iter().enumerate() {
        let (end_b, end_a) = (b.wire.ends[ib].cp, a.wire.ends[ia].cp);
        if same(end_b, end_a) {
            continue;
        }
        let (eb, ea) = (&b.ends[ib], &a.ends[ia]);
        let (ob, oa) = pairs[1 - k];
        let (other_b, other_a) = (b.wire.ends[ob].cp, a.wire.ends[oa].cp);
        let keeps = matches!(
            ea.treatment,
            EndTreatment::Ferrule { .. } | EndTreatment::TwinFerrule { .. } | EndTreatment::RingLug
        );
        out.push(ReworkChange::End(MovedEnd {
            from: end_label(base, b, end_b, s.base.name),
            to: end_label(now, a, end_a, s.now.name),
            stays: same(other_b, other_a).then(|| end_label(now, a, other_a, s.now.name)),
            made: (keeps && same_made(eb, ea)).then(|| made(now, s.now.numbers, ea, size(a))),
            marker: !lines(ea).is_empty() && lines(eb) == lines(ea),
            stays_remarked: same(other_b, other_a) && lines(&a.ends[oa]) != lines(&b.ends[ob]),
            stays_marked: !lines(&a.ends[oa]).is_empty(),
            anew: false,
        }));
    }
    // An end made another way and a marker that says another text, on the same CP or on the CP a moved end goes to.
    let mut remarked = Vec::new();
    for (ib, ia) in pairs {
        let end_a = a.wire.ends[ia].cp;
        let (eb, ea) = (&b.ends[ib], &a.ends[ia]);
        if !same_made(eb, ea) {
            out.push(ReworkChange::RemakeEnd(
                end_label(now, a, end_a, s.now.name),
                made_before(s, eb, size(b)),
                made(now, s.now.numbers, ea, size(a)),
            ));
        }
        if lines(eb) != lines(ea) {
            let (was, is) = texts_of((&lines(eb), &eb.marker_said), (&lines(ea), &ea.marker_said));
            out.push(ReworkChange::Remark(
                end_label(now, a, end_a, s.now.name),
                was,
                is,
            ));
            remarked.push(u8::try_from(ia).unwrap_or(0));
        }
    }
    // A length is compared by its value: a way laid again to the same length, or one gone stale, is no change.
    let changed = match (b.length.value(), a.length.value()) {
        (None, None) => b.length != a.length,
        (x, y) => x != y,
    };
    if changed {
        out.push(ReworkChange::Length(b.length, a.length));
    }
    (out, remarked)
}

/// An end of a wire of size `wire` as a Re-make end change prints it, the twin partner by its number in `numbers`.
fn made(q: &Q, numbers: &Numbers, e: &EndRecord, wire: Option<Csa>) -> EndMade {
    let partner = match e.treatment {
        EndTreatment::TwinFerrule { partner: Some(p), .. } => numbers.get(&p).cloned().flatten(),
        _ => None,
    };
    made_with_partner(q, e, wire, partner, None)
}

/// The release's end as a Re-make end change prints it: when its twin partner is still in `now` under another number,
/// names its current number with the old one beside it ([`Pair::partner_number`]).
fn made_before(s: &Pair, e: &EndRecord, wire: Option<Csa>) -> EndMade {
    let (partner, partner_was) = match e.treatment {
        EndTreatment::TwinFerrule { partner: Some(p), .. } => match s.partner_number(p) {
            Some((now, was)) => (Some(now), was),
            None => (None, None),
        },
        _ => (None, None),
    };
    made_with_partner(s.base.q, e, wire, partner, partner_was)
}

fn made_with_partner(
    q: &Q,
    e: &EndRecord,
    wire: Option<Csa>,
    partner: Option<String>,
    partner_was: Option<String>,
) -> EndMade {
    let ferrule = e
        .part
        .and_then(|p| q.parts().get(p))
        .and_then(|c| c.item.sections.ferrule.clone());
    EndMade {
        treatment: e.treatment,
        wire,
        colour: ferrule.as_ref().and_then(|f| f.colour.clone()),
        stud: ferrule.and_then(|f| f.stud).map(|s| s.as_str().to_owned()),
        partner,
        partner_was,
    }
}

/// One state of the rework list as its reasons read it: its wires by ID and their printed numbers, and how the list
/// names its devices.
struct State<'a> {
    q: &'a Q,
    by_id: BTreeMap<Id<Connection>, &'a WireRecord>,
    numbers: &'a Numbers,
    name: &'a Naming<'a>,
}

impl<'a> State<'a> {
    fn of(q: &'a Q, set: &'a [WireRecord], numbers: &'a Numbers, name: &'a Naming<'a>) -> State<'a> {
        State {
            q,
            by_id: set.iter().map(|r| (r.wire.id, r)).collect(),
            numbers,
            name,
        }
    }

    /// The printed number of the wire `w`; `None` for a core and a wire this state does not have.
    fn number(&self, w: Id<Connection>) -> Option<String> {
        self.numbers.get(&w).cloned().flatten()
    }

    /// Whether the wire `w` lands on `cp` in this state.
    fn lands(&self, w: Id<Connection>, cp: CpRef) -> bool {
        self.by_id
            .get(&w)
            .is_some_and(|r| r.wire.ends.iter().any(|e| e.cp == cp))
    }
}

/// The release and now, as the reasons read them.
struct Pair<'a> {
    base: State<'a>,
    now: State<'a>,
    /// The same wire in both states.
    ids: Ids,
    /// The same connection point in both states.
    points: &'a Points,
}

impl Pair<'_> {
    /// How a wire `p_base` of the release is named to the fitter: if it is still in `now` (under `ids.now_of`), its
    /// number on the current papers with its release number beside it where they differ; if it is pulled, its release
    /// number alone.
    fn partner_number(&self, p_base: Id<Connection>) -> Option<(String, Option<String>)> {
        let was = self.base.number(p_base);
        let p_now = self.ids.now_of(p_base);
        if self.now.by_id.contains_key(&p_now)
            && let Some(is) = self.now.number(p_now)
        {
            return Some((is.clone(), was.filter(|w| w != &is)));
        }
        was.map(|w| (w, None))
    }
}

/// Why a kept wire, `b` in the release and `a` now, has the changes `changes` where nobody changed it by name (doc 13
/// §3.5, "Reason"). Each reason is a cause the two states show; a change whose cause they do not tell apart gets none:
///
/// - Replace: a size or colour not set on the wire itself follows its connection shared with other wires, its
///   potential, the project's rules or its cable ([`ReworkReason::Follows`]); a wire part not named on the wire follows
///   the same or the workshop's stock by size and colour ([`ReworkReason::PartFollows`]).
/// - Re-make end (an end on the same clamp, not set by hand, of a wire whose own size and wire part are kept): the
///   release's twin partner pulled, moved off the clamp, of another size, or now made on the other side of shop and
///   site ([`ReworkReason::SiteApart`]); the new partner new on the clamp ([`ReworkReason::Joined`]), of another size,
///   or freed because its own partner of the release was pulled, moved off or resized; else the workshop's Ferrules or Two wires
///   in one clamp, or the clamp's part, where they changed; a part alone re-made, the workshop's Stock.
/// - Move end: the device the end landed on is gone. (A moved end the wire no longer reaches is [`reach`](self::reach::reach)'s.)
/// - Check length (a length no person typed that differs by more than the wire has to spare, of a wire whose ends stay): the way gone stale and why, the way laid for the release's wiring gone,
///   the way laid where there was none, laid again (another run or door crossing), and each of Reserve per end, Door
///   loop (a way into a door) and Cut to that changed.
fn reasons(s: &Pair, b: &WireRecord, a: &WireRecord, changes: &[ReworkChange]) -> Vec<ReworkReason> {
    let mut out = Vec::new();
    for c in changes {
        match c {
            ReworkChange::Size(..) => out.extend(follows(&s.now, a, true)),
            ReworkChange::Colour(..) => out.extend(follows(&s.now, a, false)),
            ReworkChange::WirePart(..) => out.extend(part_follows(&s.now, a)),
            _ => {}
        }
    }
    // A wire's own new size or wire part re-makes its ends: that change is in the row itself.
    let own = changes
        .iter()
        .any(|c| matches!(c, ReworkChange::Size(..) | ReworkChange::WirePart(..)));
    let size = |r: &WireRecord| r.csa.as_ref().map(|p| p.value.clone());
    let partner_at = |r: &WireRecord, cp: CpRef| {
        r.wire
            .ends
            .iter()
            .position(|e| e.cp == cp)
            .and_then(|i| match r.ends[i].treatment {
                EndTreatment::TwinFerrule { partner, .. } => partner,
                _ => None,
            })
    };
    let workshop = |q: &Q| q.project().settings.workshop.clone();
    let (shop_b, shop_a) = (workshop(s.base.q), workshop(s.now.q));
    for (ia, end) in a.wire.ends.iter().enumerate() {
        let cp = end.cp;
        let Some(ib) = b.wire.ends.iter().position(|e| s.points.in_now(e.cp) == Some(cp)) else {
            continue;
        };
        let base_cp = b.wire.ends[ib].cp;
        let (eb, ea) = (&b.ends[ib], &a.ends[ia]);
        let by_hand = [eb, ea]
            .iter()
            .any(|e| e.treated_by == crate::treatment::TreatedBy::Hand);
        let parts = |e: &EndRecord, q: &Q| part_number(q, e.part.map(PartRef::new).as_ref());
        let reparted = parts(eb, s.base.q) != parts(ea, s.now.q);
        let same = s.ids.same_treatment(eb.treatment, ea.treatment);
        if own || by_hand || (same && !reparted) {
            continue;
        }
        if same {
            // The same treatment with another part: the stock gave it.
            if shop_b.stock != shop_a.stock {
                out.push(ReworkReason::Setting(WorkshopSetting::Stock));
            }
            continue;
        }
        let at = end_label(s.now.q, a, cp, s.now.name);
        let first = out.len();
        // The partners by the release's ID and by now's; each compared as the same wire in both states (`s.ids`).
        let (pb, pa) = (partner_at(b, base_cp), partner_at(a, cp));
        // The release's partner: pulled, moved off, of another size, or made on the other side of shop and site.
        if let Some(p) = pb.filter(|p| Some(s.ids.now_of(*p)) != pa)
            && let Some((partner, was)) = s.partner_number(p)
        {
            let at = at.clone();
            let before = s.base.by_id.get(&p);
            let p_now = s.ids.now_of(p);
            out.extend(match s.now.by_id.get(&p_now) {
                None => Some(ReworkReason::PartnerPulled { at, partner }),
                Some(_) if !s.now.lands(p_now, cp) => Some(ReworkReason::PartnerLeft { at, partner, was }),
                Some(r) if before.map(|x| size(x)) != Some(size(r)) => {
                    Some(ReworkReason::PartnerResized { at, partner, was })
                }
                Some(r)
                    if r.flags.field != a.flags.field
                        && before.is_some_and(|x| x.flags.field == b.flags.field) =>
                {
                    Some(ReworkReason::SiteApart {
                        at,
                        partner,
                        was,
                        partner_on_site: r.flags.field,
                    })
                }
                Some(_) => None,
            });
        }
        // Now's partner: new on the clamp, of another size, or freed by its own partner of the release.
        if let Some(p) = pa.filter(|p| Some(s.ids.base_of(*p)) != pb)
            && let Some(wire) = s.now.number(p)
        {
            let p_base = s.ids.base_of(p);
            let before = s.base.by_id.get(&p_base);
            if !s.base.lands(p_base, base_cp) {
                out.push(ReworkReason::Joined { at: at.clone(), wire });
            } else if before.map(|x| size(x)) != s.now.by_id.get(&p).map(|r| size(r)) {
                let was = s.base.number(p_base).filter(|w| w != &wire);
                out.push(ReworkReason::PartnerResized {
                    at: at.clone(),
                    partner: wire,
                    was,
                });
            } else if let Some(freed) = before
                .and_then(|x| partner_at(x, base_cp))
                .filter(|o| *o != b.wire.id)
                && let Some((wire, was)) = s.partner_number(freed)
            {
                let at = at.clone();
                let freed_now = s.ids.now_of(freed);
                match s.now.by_id.get(&freed_now) {
                    None => out.push(ReworkReason::ClampPulled { at, wire }),
                    Some(_) if !s.now.lands(freed_now, cp) => {
                        out.push(ReworkReason::ClampLeft { at, wire, was });
                    }
                    Some(r) if s.base.by_id.get(&freed).map(|x| size(x)) != Some(size(r)) => {
                        out.push(ReworkReason::ClampResized { at, wire, was });
                    }
                    Some(_) => {}
                }
            }
        }
        // Else what decides the end's treatment, where it changed.
        if out.len() == first {
            if shop_b.ferrules != shop_a.ferrules {
                out.push(ReworkReason::Setting(WorkshopSetting::Ferrules));
            }
            if shop_b.two_wires != shop_a.two_wires {
                out.push(ReworkReason::Setting(WorkshopSetting::TwoWires));
            }
            if crate::treatment::clamp_of(s.base.q, base_cp) != crate::treatment::clamp_of(s.now.q, cp) {
                out.push(ReworkReason::ClampPart(at));
            }
        }
    }
    // An end moved off a device that is gone.
    for e in &b.wire.ends {
        if a.wire.ends.iter().any(|x| s.points.in_now(e.cp) == Some(x.cp)) {
            continue;
        }
        let device = s.base.q.functions().get(e.cp.function).and_then(|f| f.device);
        if let Some(d) = device
            && s.now.q.devices().get(d).is_none()
        {
            out.push(ReworkReason::DeviceGone((s.base.name)(d, None)));
        }
    }
    // A length no person typed, on a wire whose ends stay: a moved end's new way is the row's own change.
    if changes.iter().any(|c| matches!(c, ReworkChange::Length(..)))
        && !changes.iter().any(|c| matches!(c, ReworkChange::End(..)))
    {
        // A way that went stale, or stale for another reason.
        if let WireLength::Stale { why, .. } = a.length
            && !matches!(b.length, WireLength::Stale { why: was, .. } if was == why)
            && !matches!(b.length, WireLength::Typed(_))
        {
            out.push(ReworkReason::WayStale(why));
        }
        match (b.length, a.length) {
            (WireLength::Typed(_), _) | (_, WireLength::Typed(_)) => {}
            (WireLength::Routed { .. } | WireLength::Stale { .. }, WireLength::Missing) => {
                out.push(ReworkReason::WayGone);
            }
            (WireLength::Missing, WireLength::Routed { .. } | WireLength::Stale { .. }) => {
                out.push(ReworkReason::Laid);
            }
            (
                WireLength::Routed { run, door, .. } | WireLength::Stale { run, door, .. },
                WireLength::Routed {
                    run: run_now,
                    door: door_now,
                    ..
                }
                | WireLength::Stale {
                    run: run_now,
                    door: door_now,
                    ..
                },
            ) => {
                if (run, door) != (run_now, door_now) {
                    out.push(ReworkReason::Rerouted);
                }
                use crate::layout::{door_loop, reserve};
                if reserve(s.base.q) != reserve(s.now.q) {
                    out.push(ReworkReason::Setting(WorkshopSetting::Reserve));
                }
                if (door || door_now) && door_loop(s.base.q) != door_loop(s.now.q) {
                    out.push(ReworkReason::Setting(WorkshopSetting::DoorLoop));
                }
                // The increment in force: what one nanometre is cut to.
                if crate::cut_to(s.base.q, 1) != crate::cut_to(s.now.q, 1) {
                    out.push(ReworkReason::Setting(WorkshopSetting::CutTo));
                }
            }
            _ => {}
        }
    }
    out.dedup();
    out
}

/// What the size (`size`) or the colour of `a` follows when it is not set on the wire's own connections; `None` when
/// it is, or when the wire has none.
fn follows(now: &State, a: &WireRecord, size: bool) -> Option<ReworkReason> {
    let source = if size {
        &a.csa.as_ref()?.source
    } else {
        &a.colour.as_ref()?.source
    };
    Some(ReworkReason::Follows {
        size,
        from: followed_from(now, a, source)?,
    })
}

/// What the wire part of `a` follows when it is not named on the wire's own connections: the source of the one its
/// chain names, else the workshop's stock, or that the stock has none of its size and colour
/// ([`ReworkReason::NotInStock`]); `None` when the wire names it.
fn part_follows(now: &State, a: &WireRecord) -> Option<ReworkReason> {
    let props = a.wire.potentials.iter().find_map(|p| {
        now.q
            .get::<crate::wire_props::WirePropsOf>(*p)
            .wires
            .get(&a.wire.id)
            .cloned()
    });
    let from = match props.and_then(|p| p.wire_part) {
        Some(named) => followed_from(now, a, &named.source)?,
        None if a.wire_part.is_none() => {
            return Some(ReworkReason::NotInStock {
                csa: a.csa.as_ref().map(|p| p.value.clone()),
                colour: a.colour.as_ref().map(|p| p.value.clone()),
            });
        }
        None => FollowedFrom::Stock,
    };
    Some(ReworkReason::PartFollows(from))
}

/// What a value of `a` from `source` follows; `None` for one set on the wire's own connections.
fn followed_from(
    now: &State,
    a: &WireRecord,
    source: &crate::wire_props::PropSource,
) -> Option<FollowedFrom> {
    use crate::wire_props::PropSource;
    Some(match source {
        PropSource::Override(c) if a.wire.own.contains(c) => return None,
        PropSource::Override(c) => FollowedFrom::Shared(
            now.by_id
                .values()
                .filter(|r| r.wire.id != a.wire.id && r.wire.constituents.contains(c))
                .filter_map(|r| now.number(r.wire.id))
                .collect(),
        ),
        PropSource::Conductor(c) => {
            let cable = now.q.table::<ew_schema::Conductor>().get(*c).map(|k| k.cable)?;
            FollowedFrom::Cable((now.name)(cable, None))
        }
        PropSource::PotentialDef(p) => FollowedFrom::Potential(
            now.q
                .table::<ew_schema::PotentialDef>()
                .get(*p)
                .map(|d| d.name.as_str().to_owned())?,
        ),
        PropSource::ColourRow { .. } | PropSource::SizeRow { .. } | PropSource::BuiltIn { .. } => {
            FollowedFrom::Rules
        }
    })
}

/// An end of a wire as the rework list's Change cell and the Renumber wires card name it: its CP's label with the device
/// written by `name`, `ext. <name>` for an external end.
pub fn end_label(q: &Q, r: &WireRecord, cp: CpRef, name: &Naming) -> String {
    let external = r
        .wire
        .ends
        .iter()
        .any(|e| e.cp == cp && e.kind == EndKind::External);
    let label = cp_label_with(q, cp, name);
    if external { format!("ext. {label}") } else { label }
}

/// The part number a wire part prints (`printed_part`), `None` without one or for a part the project does not hold.
fn part_number(q: &Q, part: Option<&PartRef>) -> Option<String> {
    part.and_then(|p| crate::printed_part(q, p))
        .map(|c| c.item.part_number.as_str().to_owned())
}
