// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a thing with a length still reaches (doc 13-rework-cabinet §3.5.3, rule 5): one rule for a wire, a cable, a
//! bus cable, a tube and the lead of a plugged device. A thing an end of which stands on something that stands
//! elsewhere or on a rail that is another one, or whose way of the release ran through a duct or over a door's hinge
//! that moved, went or was replaced, has a row, whatever Route has done since: it is cut anew where its new length is
//! known and exceeds the old one by more than the workshop's Reserve per end, else the fitter checks it. Only a thing
//! whose ends all stand on one device, and whose way ran through nothing that changed, goes along with it and has none.

use ew_ids::Id;
use ew_l10n::Text;
use ew_model::EndpointKey;
use ew_schema::{CommittedRoute, Device, Function};
use ew_units::Nm;

use super::cabinet::Cabinet;
use super::{LengthOf, ReworkAction, ReworkReason};
use crate::fluid_rows::TubeLength;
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

impl From<WireLength> for Length {
    fn from(l: WireLength) -> Length {
        match l {
            WireLength::Typed(n) => Length::Typed(n),
            WireLength::Routed { length, .. } => Length::Laid(length),
            WireLength::Stale { .. } | WireLength::WithCable(_) | WireLength::Missing => Length::Unknown,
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
    /// What moved under its ends, and what became of the rails, ducts and doors that carried it.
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
    for (i, at) in cabinet.stretched(run.ends) {
        let name = &run.ends[i].name;
        if run.landed.contains(name) {
            continue;
        }
        to = to.or(Some(name));
        let moved = ReworkReason::Moved(crate::short_tag(cabinet.now(), at));
        if !out.moved.contains(&moved) {
            out.moved.push(moved);
        }
    }
    for (end, changed) in cabinet.carried(run.ends, run.way) {
        // A way that is another one ends where the wire's ends are: it is cut to reach the last.
        to = to.or(end.map_or(run.ends.last(), |i| run.ends.get(i)).map(|e| &e.name));
        if !out.moved.contains(&changed) {
            out.moved.push(changed);
        }
    }
    let Some(to) = to else { return out };
    // A length a person typed, and did not type again when the device went elsewhere, says nothing of the new way.
    let typed_before =
        run.landed.is_empty() && matches!((run.was, run.is), (Length::Typed(x), Length::Typed(y)) if x == y);
    let reserve = crate::layout::reserve(cabinet.now());
    out.why = match (run.was.known(), run.is.known().filter(|_| !typed_before)) {
        (_, None) => Some(ReworkReason::LengthUnknown(run.of)),
        (Some(was), Some(is)) if is.0.saturating_sub(was.0) > reserve.0 => Some(ReworkReason::TooShort {
            of: run.of,
            by: Nm(is.0.saturating_sub(was.0)),
            to: to.clone(),
        }),
        _ => None,
    };
    out
}
