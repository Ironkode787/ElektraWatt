// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `assembly_rows(strip)`: what the assembly list prints of one strip (doc 13 §6.1, FR-MFG-016): where it goes and how
//! long it is, then every item in the order the fitter mounts it from the rail's start.
//!
//! The items are `strip_layout`'s (the terminals by `seq`, the accessories their parts stand after a terminal, the
//! strip's own) with the end brackets the rail gives the strip (`group_accessories`): its start bracket before it, and
//! one after it where it ends its run. Between two strips that abut stands one bracket, the start bracket of the strip
//! that follows: that strip names the one its bracket stands against, and the strip before it ends at its end plate and
//! names the strip whose bracket closes it. A strip on no rail counts two brackets, as `part_accessories` does. The items read from the rail's start, the end nearest its
//! surface's datum corner, as the rail's own block counts (`rail_assembly`): a strip turned on its rail, or on a rail
//! measured from its other end, lists its last terminal first. The bridges are the list's own block (`bridge_groups`), not read here.

use ew_ids::Id;
use ew_schema::{Carrier, CarrierKind, CarrierRef, Device, LibCopy, Part, PartRef, Placement};

use crate::Q;
use crate::accessories::{StripBracket, strip_bracket};
use crate::cut_list::cut_to;
use crate::layout::{
    BracketRole, CarrierLabelKind, GroupAccessories, Quarter, RailOccupancy, StripItemKind, StripLayout,
    carrier_label, carrier_length, carrier_order, fitted_items, from_rail_start, places_strip,
    rail_measured_back, runs,
};

/// What one row of a strip's mounting order is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssemblyItemKind {
    /// An end bracket of the strip ([`strip_bracket`]); `start`: its start bracket, at the end the strip starts at on its
    /// rail (a turned strip's last terminal stands there), which
    /// holds the strip's marker.
    EndBracket {
        /// The strip's start bracket.
        start: bool,
    },
    /// An item of `strip_layout`: a terminal, an accessory its terminals' parts stand there, the strip's own.
    Item(StripItemKind),
}

/// One row of a strip's mounting order ([`StripAssembly::items`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssemblyItem {
    /// What it is.
    pub kind: AssemblyItemKind,
    /// Its part: a terminal's primary part, the accessory's or the bracket's part.
    pub part: Option<PartRef>,
    /// Its width along the strip in nanometres, `mech.width`; `None` when its part has none.
    pub width: Option<i128>,
}

/// Where a strip stands on its rail ([`StripAssembly::on`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnRail {
    /// The rail.
    pub rail: Id<Carrier>,
    /// The rail's number among its surface's rails (doc 12 §5.4: "Rail 1").
    pub number: u32,
    /// Where the strip starts with its end brackets, in nanometres from the rail's start: the end nearest its
    /// surface's datum corner ([`crate::layout::RailStart`]), as the rail's own block measures.
    pub from: i128,
    /// Where it ends with its end brackets.
    pub to: i128,
    /// The rail's cut length: its path length rounded up to the project's cut increment ([`cut_to`]); `None` for a
    /// rail without a derivable length.
    pub cut: Option<i128>,
    /// The strip is turned on the rail: its first terminal stands at the right.
    pub turned: bool,
    /// The strip before it in its run: its start bracket stands against that strip's end.
    pub abuts: Option<Id<Device>>,
    /// The strip after it in its run whose start bracket closes this one, which then has no bracket after it.
    pub closed_by: Option<Id<Device>>,
}

/// What the assembly list prints of one strip (see the module documentation).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StripAssembly {
    /// The strip.
    pub strip: Id<Device>,
    /// Where it stands: its first placement as a whole on a rail (by the rails' legend order); `None` on no rail.
    pub on: Option<OnRail>,
    /// Its terminals.
    pub terminals: usize,
    /// Its length with its end brackets, in nanometres; the items without a width count none.
    pub length: i128,
    /// An item has no width, so the length is at least [`StripAssembly::length`].
    pub width_missing: bool,
    /// How many end brackets it takes: two on no rail, else those its rail gives it.
    pub brackets: usize,
    /// The items in mounting order from the rail's start.
    pub items: Vec<AssemblyItem>,
}

/// The width of a part, `mech.width`; `None` without one.
fn width_of(q: &Q, part: &PartRef) -> Option<i128> {
    q.table::<LibCopy<Part>>()
        .get(part.copy)
        .and_then(|c| c.item.mech.as_ref())
        .and_then(|m| m.width)
        .map(|w| i128::from(w.0))
}

/// The strip's placement as a whole on a rail that comes first in the rails' legend order, then by placement ID.
fn rail_placement(q: &Q, strip: &Device) -> Option<(Id<Placement>, Id<Carrier>)> {
    let placements = q.table::<Placement>();
    let carriers = q.table::<Carrier>();
    q.idx()
        .placements_of_device(strip.id)
        .filter_map(|p| {
            let pl = placements.get(p)?;
            let CarrierRef::Carrier(c) = pl.carrier else {
                return None;
            };
            let rec = carriers.get(c)?;
            (rec.kind == CarrierKind::Rail && places_strip(q, strip, pl.part.as_ref()))
                .then(|| (carrier_order(c, rec), p, c))
        })
        .min()
        .map(|(_, p, c)| (p, c))
}

/// Where `strip`, placed by `placement` on `rail`, stands with its brackets, and which of its two brackets the rail gives
/// it (before, after).
fn on_rail(
    q: &Q,
    strip: Id<Device>,
    placement: Id<Placement>,
    rail: Id<Carrier>,
) -> Option<(OnRail, bool, bool)> {
    let occupancy = q.get::<RailOccupancy>(rail);
    let o = occupancy.iter().find(|o| o.placement == placement)?;
    let brackets = q.get::<GroupAccessories>(rail);
    let own: Vec<_> = brackets.iter().filter(|b| b.placement == placement).collect();
    let before = own.iter().find(|b| b.role == BracketRole::Before);
    let after = own.iter().find(|b| b.role == BracketRole::After);
    // The strips before and after it in its run; the one after closes it with its start bracket where this one has no
    // bracket after it.
    let items = fitted_items(q, rail);
    let placements = q.table::<Placement>();
    let neighbour = |run: &[usize], k: Option<usize>| {
        let p = items.get(*run.get(k?)?)?.placement?;
        Some((p, placements.get(p)?.device))
    };
    let (abuts, next) = runs(&items)
        .iter()
        .find_map(|run| {
            let at = run.iter().position(|k| items[*k].placement == Some(placement))?;
            Some((neighbour(run, at.checked_sub(1)), neighbour(run, Some(at + 1))))
        })
        .unwrap_or((None, None));
    let closed_by = next
        .filter(|(p, _)| {
            after.is_none()
                && brackets
                    .iter()
                    .any(|b| b.placement == *p && b.role == BracketRole::Before)
        })
        .map(|(_, d)| d);
    // The strip before it in its run, against whose end its start bracket stands; none without a start bracket.
    let abuts = abuts.map(|(_, d)| d).filter(|d| *d != strip && before.is_some());
    let flipped = q
        .table::<Placement>()
        .get(placement)
        .is_some_and(|p| Quarter::of(p.pose.q) == Some(Quarter::HALF));
    let number = carrier_label(q, rail)
        .filter(|l| l.kind == CarrierLabelKind::Rail)
        .map_or(0, |l| l.n);
    let (from, to) = from_rail_start(
        q,
        rail,
        (
            before.map_or(o.s0, |b| b.s0.min(o.s0)),
            after.map_or(o.s1, |b| b.s1.max(o.s1)),
        ),
    );
    Some((
        OnRail {
            rail,
            number,
            from,
            to,
            cut: carrier_length(q, rail).map(|l| cut_to(q, l)),
            turned: flipped,
            abuts,
            closed_by,
        },
        before.is_some(),
        after.is_some(),
    ))
}

/// `assembly_rows(strip)`: what the assembly list prints of `strip` (see the module documentation); `None` for a
/// missing device, a device that is not a strip and a strip that is not fitted.
pub fn assembly_rows(q: &Q, strip: Id<Device>) -> Option<StripAssembly> {
    let dev = q.devices().get(strip).cloned()?;
    dev.aspects
        .strip
        .as_ref()
        .filter(|_| crate::is_fitted(q, strip))?;
    let bracket: Option<StripBracket> = strip_bracket(q, &dev);
    let placed = rail_placement(q, &dev).and_then(|(p, c)| on_rail(q, strip, p, c));
    let (bracket_before, bracket_after) = match &placed {
        Some((_, before, after)) => (*before, *after),
        None => (bracket.is_some(), bracket.is_some()),
    };
    let bracket_item = |start: bool| AssemblyItem {
        kind: AssemblyItemKind::EndBracket { start },
        part: bracket.as_ref().map(|b| b.part.clone()),
        width: bracket.as_ref().and_then(|b| width_of(q, &b.part)),
    };
    let mut middle: Vec<AssemblyItem> = q
        .get::<StripLayout>(strip)
        .iter()
        .map(|item| AssemblyItem {
            kind: AssemblyItemKind::Item(item.kind.clone()),
            part: item.part.clone(),
            width: item.width,
        })
        .collect();
    let turned = placed.as_ref().is_some_and(|(on, _, _)| on.turned);
    if turned {
        middle.reverse();
    }
    let mut items = Vec::new();
    if bracket_before {
        items.push(bracket_item(true));
    }
    items.extend(middle);
    if bracket_after {
        items.push(bracket_item(false));
    }
    // Along the rail's path so far; from its other end where the rail is measured from there.
    if placed
        .as_ref()
        .is_some_and(|(on, _, _)| rail_measured_back(q, on.rail))
    {
        items.reverse();
    }
    let terminals = items
        .iter()
        .filter(|i| matches!(i.kind, AssemblyItemKind::Item(StripItemKind::Terminal(_))))
        .count();
    let width_missing = items.iter().any(|i| i.width.is_none());
    let brackets = items
        .iter()
        .filter(|i| matches!(i.kind, AssemblyItemKind::EndBracket { .. }))
        .count();
    let summed: i128 = items.iter().filter_map(|i| i.width).fold(0, i128::saturating_add);
    let on = placed.map(|(on, _, _)| on);
    let length = on.as_ref().map_or(summed, |on| on.to.saturating_sub(on.from));
    Some(StripAssembly {
        strip,
        on,
        terminals,
        length,
        width_missing,
        brackets,
        items,
    })
}
