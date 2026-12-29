// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a thing with a length still reaches (doc 13-rework-cabinet §3.5.9): one rule for a wire, a cable, a bus cable,
//! a tube and the lead of a plugged device. It lies along points: its ends, and of a way the release stored what held it
//! in a duct and over a door's hinge. Where one of them lies further from its place in the release than the workshop's
//! Reserve per end the release was cut with, or has none any more, or where neighbouring points went apart by more in all
//! than both ends spare, the thing has a row, whatever Route has done since: it is cut anew where its new length is known
//! and exceeds the old one by more than that reserve, else the fitter checks it. A rail holds no point, and a duct's
//! record is never asked. Ends that all stand on one device go along with it.

use ew_ids::Id;
use ew_l10n::Text;
use ew_model::EndpointKey;
use ew_schema::{CommittedRoute, Device, Function};
use ew_units::Nm;

use super::cabinet::Cabinet;
use super::{LengthOf, ReworkAction, ReworkReason};
use crate::Q;
use crate::fluid_rows::TubeLength;
use crate::layout::{MEET, routed_length};
use crate::wire_record::WireLength;

/// A length as the rule reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Length {
    /// Typed by a person.
    Typed(Nm),
    /// Of a way that holds.
    Laid(Nm),
    /// None, an estimate, or one of a way that no longer holds.
    Unknown,
}

impl Length {
    fn known(self) -> Option<Nm> {
        match self {
            Length::Typed(n) | Length::Laid(n) => Some(n),
            Length::Unknown => None,
        }
    }
}

impl Length {
    /// The length `l` of a wire, one that Route laid made with the settings of the release `base`: a setting that the
    /// shop changed since makes no wire too short.
    pub fn of_wire(base: &Q, l: WireLength) -> Length {
        match l {
            WireLength::Typed(n) => Length::Typed(n),
            WireLength::Routed { run, door, .. } => Length::Laid(routed_length(base, run, door)),
            WireLength::Stale { .. }
            | WireLength::WithCable(_)
            | WireLength::Missing
            | WireLength::NotLaid(_) => Length::Unknown,
        }
    }
}

impl From<TubeLength> for Length {
    fn from(l: TubeLength) -> Length {
        match l {
            TubeLength::Typed(n) => Length::Typed(n),
            TubeLength::Estimate { .. } | TubeLength::Missing => Length::Unknown,
        }
    }
}

/// An end of a thing with a length.
pub(super) struct End {
    /// The device it is at; `None` for one outside the project and at a branch.
    pub device: Option<Id<Device>>,
    /// The function of the device it lands on, which tells its place where the device has several.
    pub function: Option<Id<Function>>,
    pub name: Text,
}

impl End {
    /// The end at the node `at`, on `device` where it is one's.
    pub fn at(at: EndpointKey, device: Option<Id<Device>>, name: Text) -> End {
        let function = match at {
            EndpointKey::Cp(f, _) => Some(f),
            EndpointKey::Junction(_) => None,
        };
        End {
            device,
            function,
            name,
        }
    }
}

/// A kept thing with a length.
pub(super) struct Run<'r> {
    /// What it is.
    pub of: LengthOf,
    /// Its ends as they are now; of a cable the ends of all its cores.
    pub ends: &'r [End],
    /// The names of the ends that land elsewhere than in the release, which its row says itself.
    pub landed: &'r [Text],
    /// The way it ran in the release; only a wire has one.
    pub way: Option<&'r CommittedRoute>,
    /// Its length in the release.
    pub was: Length,
    /// Its length now.
    pub is: Length,
}

/// What the rule says of a thing.
#[derive(Default)]
pub(super) struct Reach {
    /// What moved under its ends, and what became of the ducts and doors that held a point that moved.
    pub moved: Vec<ReworkReason>,
    /// That it is too short, or that its new length is not known.
    pub why: Option<ReworkReason>,
}

impl Reach {
    /// Whether it is cut anew.
    pub fn is_short(&self) -> bool {
        matches!(self.why, Some(ReworkReason::TooShort { .. }))
    }

    /// What the fitter does: he cuts it anew (`replace`), whatever else its row says; else the first of its row's own
    /// actions `own` and, where something moved under it, Check length.
    pub fn action(&self, replace: ReworkAction, own: Option<ReworkAction>) -> Option<ReworkAction> {
        if self.is_short() {
            return Some(replace);
        }
        let check = (!self.moved.is_empty()).then_some(ReworkAction::CheckLength);
        own.into_iter().chain(check).min()
    }
}

/// Whether the kept thing `run` still reaches (see the module documentation).
pub(super) fn reach(cabinet: &Cabinet<'_>, run: &Run<'_>) -> Reach {
    let mut out = Reach::default();
    let mut to = run.landed.first();
    // A length a person typed, and did not type again when the device went elsewhere, says nothing of the new way.
    let typed_before =
        run.landed.is_empty() && matches!((run.was, run.is), (Length::Typed(x), Length::Typed(y)) if x == y);
    let (was, is) = (run.was.known(), run.is.known().filter(|_| !typed_before));
    let longer = (was.zip(is)).map(|(was, is)| i128::from(is.0) - i128::from(was.0));
    // Points that each moved less than the piece has to spare count together, unless its new length says that it reaches:
    // each that went at all is named.
    let reaches = longer.is_some_and(|by| by <= cabinet.spare());
    let least = if to.is_none() && !reaches && cabinet.adds_up(run.ends, run.way) {
        MEET
    } else {
        cabinet.spare()
    };
    for (i, at) in cabinet.stretched(run.ends, least) {
        let name = &run.ends[i].name;
        if run.landed.contains(name) {
            continue;
        }
        to = to.or(Some(name));
        let moved = ReworkReason::Moved(cabinet.tag(cabinet.now(), at));
        if !out.moved.contains(&moved) {
            out.moved.push(moved);
        }
    }
    for changed in cabinet.carried(run.way, least) {
        // A way that is another one ends where the wire's ends are: it is cut to reach the last.
        to = to.or(run.ends.last().map(|e| &e.name));
        if !out.moved.contains(&changed) {
            out.moved.push(changed);
        }
    }
    let Some(to) = to else { return out };
    out.why = match longer {
        _ if is.is_none() => Some(ReworkReason::LengthUnknown(run.of)),
        Some(by) if by > cabinet.spare() => Some(ReworkReason::TooShort {
            of: run.of,
            by: Nm(i64::try_from(by).unwrap_or(i64::MAX)),
            to: to.clone(),
        }),
        _ => None,
    };
    out
}
