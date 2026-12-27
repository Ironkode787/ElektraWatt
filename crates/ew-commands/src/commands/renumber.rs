// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `numbering.renumber` (`RenumberDevices`, FR-NUM-008, FR-NUM-009), page-based scheme only (the scheme
//! catalogue, structure scopes and tombstones are not built yet); and `numbering.renumber_wires` (`RenumberWires`,
//! doc 08 §5.4), which puts the wires' stored numbers back in drawing order.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{DeviceTag, Q};
use ew_ids::Id;
use ew_mltext::Ident;
use ew_schema::{AssignedNumber, Connection, Device, NumberSpec, Page, TagScheme};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::numbering::{self, CounterScope};
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// A device of a numbering group with the position (x, y in nm) of its main representation.
type Member = (i64, i64, Id<Device>);

/// Which devices `numbering.renumber` renumbers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DeviceScope {
    /// The listed devices.
    Selection(#[schemars(with = "Vec<UuidS>")] Vec<Id<Device>>),
    /// The devices whose main representation is on one of the pages.
    Pages(#[schemars(with = "Vec<UuidS>")] Vec<Id<Page>>),
    /// Every device.
    Project,
}

/// The numbering scheme.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NumberingScheme {
    /// `{page}{letter}{counter}`, counters unique per page of the main representation and letter.
    #[default]
    PageBased,
}

impl NumberingScheme {
    /// Every scheme by its name as `scheme` takes it, in order: what Renumber devices… offers.
    pub const NAMES: &'static [&'static str] = &["page_based"];
}

/// Options of `numbering.renumber` (FR-NUM-009).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct RenumberOptions {
    /// Renumber only devices without a counter or whose counter collides in their scope.
    #[serde(default)]
    pub only_nonconforming: bool,
    /// Close counter gaps: counters become 1, 2, 3 … in order; otherwise a conforming counter is kept.
    pub close_gaps: bool,
}

/// What options left out read as, and the value of every member they leave out (`serde(default)` on the struct).
impl Default for RenumberOptions {
    fn default() -> RenumberOptions {
        RenumberOptions {
            only_nonconforming: false,
            close_gaps: true,
        }
    }
}

/// `numbering.renumber` (`RenumberDevices`): renumbers device counters under the page-based scheme.
///
/// The devices in scope that take part in numbering (`numbering::numbered`: no terminal aspect, no earth
/// connection, no frozen tag, default scheme; with `include_frozen` also the frozen ones) and are placed are
/// grouped by (page of the main representation, letter); a cable without a definition line takes the page of its first core, and a cable
/// on no page the project's group (`numbering::main_page`). In each group the devices are ordered by their
/// main representation's position, column first (x, then y), then by ID; a cable without a representation comes
/// after the drawn devices. Counters held by devices of the group outside the scope
/// are reserved. Then, in order:
///
/// - `only_nonconforming`: a device keeps its counter unless it has none, shares it with an earlier
///   device of the group (or a reserved one) or prints the tag a device keeping a frozen tag prints; those get the
///   lowest free counter, one that no device of the group keeps and no earlier device was given;
/// - else with `close_gaps` (the default): each device gets the lowest counter that is neither reserved
///   nor given to an earlier device, so the group reads 1, 2, 3 … in position order;
/// - else: as `only_nonconforming` (a device keeps a counter that is not reserved and not taken by an
///   earlier device; the others get the lowest free one).
///
/// **Frozen tags.** Without `include_frozen` (the default) a device with a frozen tag is left alone. With
/// `include_frozen: true`, each frozen device in scope that the scheme numbers (placed, no terminal aspect,
/// default scheme) takes part like the others and is unfrozen: `TagSpec.frozen` is cleared, keeping no
/// literal, so its tag follows the numbering rule from then on; this explicit renumber, previewed and
/// undoable like every command, is the one user action that changes a frozen tag (doc 03 §8.6). A frozen
/// device in scope that the scheme cannot number (unplaced and no cable, a terminal, a `Child` or named scheme) keeps
/// its frozen tag, because without it the tag would print "?".
///
/// Only counters (and, with `include_frozen`, frozen tags) change: identities and every reference by ID
/// stay, so the topology is identical and no reference is orphaned (FR-NUM-008). Running it
/// twice changes nothing the second time. Bulk. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenumberDevices {
    /// The devices to renumber.
    pub scope: DeviceScope,
    /// The scheme.
    #[serde(default)]
    pub scheme: NumberingScheme,
    /// Renumber and unfreeze the frozen devices in scope that the scheme numbers (default false).
    #[serde(default)]
    pub include_frozen: bool,
    /// The options.
    #[serde(default)]
    pub options: RenumberOptions,
}

/// Whether a device takes part in this renumber: page-based numbering's rule (`numbering::numbered`),
/// with a frozen tag allowed under `include_frozen`.
fn takes_part(device: &Device, include_frozen: bool) -> bool {
    device.aspects.terminal.is_none()
        && device.tag.scheme == TagScheme::Default
        && (include_frozen || device.tag.frozen.is_none())
}

impl Command for RenumberDevices {
    const NAME: &'static str = "numbering.renumber";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let in_scope: BTreeSet<Id<Device>> = match &self.scope {
            DeviceScope::Selection(devices) => {
                for d in devices {
                    tx.require::<Device>(*d)?;
                }
                devices.iter().copied().collect()
            }
            DeviceScope::Pages(pages) => {
                for p in pages {
                    tx.require::<Page>(*p)?;
                }
                tx.iter::<Device>()
                    .into_iter()
                    .map(|d| d.id)
                    .filter(|d| numbering::main_page(tx, *d).is_some_and(|p| pages.contains(&p)))
                    .collect()
            }
            DeviceScope::Project => tx.iter::<Device>().into_iter().map(|d| d.id).collect(),
        };
        // The full tags that devices keeping a frozen tag print: a device in scope that prints one of them gives its
        // counter up and takes a free one ("Renumber the newer device" of a duplicate whose keeper is frozen
        // changed nothing, the frozen tag being no counter).
        let q = Q::new(tx.base_model());
        let full = |d: Id<Device>| q.get::<DeviceTag>(d).as_ref().as_ref().map(|t| t.full.clone());
        let frozen: BTreeSet<String> = tx
            .iter::<Device>()
            .into_iter()
            .filter(|d| d.frozen_tag().is_some() && !(self.include_frozen && in_scope.contains(&d.id)))
            .filter_map(|d| full(d.id))
            .collect();
        // Numbered devices by (scope, letter), with the position of the main representation: a placed device in its
        // page's scope, a cable on no page in the project's. A cable placed through its first core
        // has no representation; it follows the drawn devices of its page, and the project's cables follow one
        // another, in ID order.
        let mut groups: BTreeMap<(CounterScope, Ident), Vec<Member>> = BTreeMap::new();
        for id in &in_scope {
            let Some(device) = tx.get::<Device>(*id) else {
                continue;
            };
            if !takes_part(&device, self.include_frozen) || numbering::earth_connection(tx, &device) {
                continue;
            }
            let (scope, x, y) = match (numbering::main_rep(tx, *id), numbering::main_page(tx, *id)) {
                (Some(rep), _) => (CounterScope::Page(rep.page), rep.pos.x.0, rep.pos.y.0),
                (None, Some(page)) => (CounterScope::Page(page), i64::MAX, i64::MAX),
                (None, None) if device.aspects.cable.is_some() => (CounterScope::Project, 0, 0),
                (None, None) => continue,
            };
            groups
                .entry((scope, device.tag.letter.clone()))
                .or_default()
                .push((x, y, *id));
        }
        let mut assignments: Vec<(Id<Device>, u32)> = Vec::new();
        for ((scope, letter), mut members) in groups {
            members.sort();
            let mut reserved: BTreeSet<u32> = numbering::devices_in_scope(tx, &letter, scope)
                .into_iter()
                .filter(|(d, _)| !in_scope.contains(d))
                .filter_map(|(_, c)| c)
                .collect();
            let counters: Vec<(Id<Device>, Option<u32>)> = members
                .iter()
                .map(|(_, _, d)| {
                    let counter = tx.get::<Device>(*d).and_then(|dev| dev.tag.counter);
                    let clash = !frozen.is_empty() && full(*d).is_some_and(|t| frozen.contains(&t));
                    if !clash {
                        return (*d, counter);
                    }
                    // The counter that prints the frozen tag is the frozen device's.
                    reserved.extend(counter);
                    (*d, None)
                })
                .collect();
            assignments.extend(assign_counters(&counters, &reserved, &self.options));
        }
        for (id, counter) in assignments {
            tx.update::<Device>(id, |d| {
                d.tag.counter = Some(counter);
                d.tag.frozen = None;
            })?;
        }
        Ok(Outcome::default())
    }
}

/// The counters of one group, `members` in position order with their current counters: see
/// [`RenumberDevices`].
///
/// The counters handed out as "lowest free" only grow (each is the lowest counter not blocked, and the
/// blocked set only grows), so a cursor past the last one handed out replaces the rescan from 1: the group
/// costs O(members + reserved) set probes instead of O(members²).
fn assign_counters(
    members: &[(Id<Device>, Option<u32>)],
    reserved: &BTreeSet<u32>,
    options: &RenumberOptions,
) -> Vec<(Id<Device>, u32)> {
    let mut out = Vec::with_capacity(members.len());
    // The lowest counter at or above `cursor` that `blocked` does not name; the cursor moves past it.
    let lowest_free = |cursor: &mut u32, blocked: &dyn Fn(u32) -> bool| {
        let mut c = *cursor;
        while c < u32::MAX && blocked(c) {
            c += 1;
        }
        *cursor = c.saturating_add(1);
        c
    };
    let mut cursor: u32 = 1;
    if options.close_gaps && !options.only_nonconforming {
        for (id, _) in members {
            let c = lowest_free(&mut cursor, &|c| reserved.contains(&c));
            out.push((*id, c));
        }
        return out;
    }
    // Keepers: the first holder of a counter that no reserved device holds.
    let mut kept: BTreeSet<u32> = BTreeSet::new();
    let mut keeps: Vec<bool> = Vec::with_capacity(members.len());
    for (_, counter) in members {
        let keep = counter.is_some_and(|c| !reserved.contains(&c) && kept.insert(c));
        keeps.push(keep);
    }
    for ((id, counter), keep) in members.iter().zip(keeps) {
        let c = match counter {
            Some(c) if keep => *c,
            _ => lowest_free(&mut cursor, &|c| reserved.contains(&c) || kept.contains(&c)),
        };
        out.push((*id, c));
    }
    out
}

/// Per page, the counters a renumber keeps clear of and the wires it numbers, in the drawing order.
type WirePlan = BTreeMap<Id<Page>, (BTreeSet<u32>, Vec<Id<Connection>>)>;

/// Which wires `numbering.renumber_wires` renumbers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum WireScope {
    /// The wires the listed connections are stretches of.
    Selection(#[schemars(with = "Vec<UuidS>")] Vec<Id<Connection>>),
    /// The wires numbered on one of the pages (the page of a wire's From end).
    Pages(#[schemars(with = "Vec<UuidS>")] Vec<Id<Page>>),
    /// Every wire.
    Project,
}

/// `numbering.renumber_wires` (`RenumberWires`, doc 08 §5.4): puts the numbers of the wires in scope back in drawing
/// order, the one thing that changes a number a wire has.
///
/// The wires in scope that are numbered on a page (no core, drawn on a page) take, per page, the counters 1, 2, 3 …
/// in the drawing order (`ew_derive::drawing_order`, FR-NUM-028), skipping every counter a wire outside the scope
/// holds on that page and every counter a number of one's own that stays prints in the page's form, so every gap
/// closes. A number of one's own (`NumberSpec::Frozen`) is left as it is unless `include_frozen` is set: then it is
/// numbered with the others and is the program's from then on. Under the scheme by potential the stored counters are
/// renumbered all the same. Nothing is refused, also after a release (the preview says what that means). Running it
/// twice changes nothing the second time. Bulk. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenumberWires {
    /// The wires to renumber.
    pub scope: WireScope,
    /// Renumber the numbers of one's own in scope too, which then become the program's (default false).
    #[serde(default)]
    pub include_frozen: bool,
}

impl RenumberWires {
    /// The number of wires this renumber gives counters (the preview card's count).
    pub fn wires_in_scope(&self, q: &Q) -> usize {
        self.plan(q).values().map(|(_, w)| w.len()).sum()
    }

    /// Per page, the counters kept clear of and the wires in scope in the drawing order.
    fn plan(&self, q: &Q) -> WirePlan {
        let chosen: BTreeSet<Id<Connection>> = match &self.scope {
            WireScope::Selection(connections) => connections
                .iter()
                .flat_map(|c| {
                    q.get::<ew_derive::ConnWireProps>(*c)
                        .iter()
                        .map(|w| w.0)
                        .collect::<Vec<_>>()
                })
                .collect(),
            _ => BTreeSet::new(),
        };
        let in_scope = |w: &ew_derive::DrawnWire, page: Id<Page>| -> bool {
            let frozen = matches!(w.number, NumberSpec::Frozen(_));
            (self.include_frozen || !frozen)
                && match &self.scope {
                    WireScope::Selection(_) => chosen.contains(&w.wire),
                    WireScope::Pages(pages) => pages.contains(&page),
                    WireScope::Project => true,
                }
        };
        let mut pages = WirePlan::new();
        for w in ew_derive::drawing_order(q) {
            let Some(page) = w.numbered_page() else { continue };
            let entry = pages.entry(page).or_default();
            if in_scope(&w, page) {
                entry.1.push(w.wire);
            } else {
                entry.0.extend(w.counter(q));
            }
        }
        pages
    }
}

impl Command for RenumberWires {
    const NAME: &'static str = "numbering.renumber_wires";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        match &self.scope {
            WireScope::Selection(connections) => {
                for c in connections {
                    tx.require::<Connection>(*c)?;
                }
            }
            WireScope::Pages(pages) => {
                for p in pages {
                    tx.require::<Page>(*p)?;
                }
            }
            WireScope::Project => {}
        }
        tx.read_every_table();
        let pages = self.plan(&Q::new(tx.base_model()));
        for (reserved, wires) in pages.into_values() {
            let mut next: u32 = 1;
            for wire in wires {
                while reserved.contains(&next) {
                    next = next.saturating_add(1);
                }
                let number = NumberSpec::Assigned(AssignedNumber::new(next));
                next = next.saturating_add(1);
                if tx.get::<Connection>(wire).is_some_and(|c| c.number != number) {
                    tx.update::<Connection>(wire, |c| c.number = number)?;
                }
            }
        }
        Ok(Outcome::default())
    }
}

#[cfg(test)]
mod tests {
    use super::NumberingScheme;

    /// `NumberingScheme::NAMES` is every scheme by its name: each reads back as the scheme that writes it, and the
    /// scheme the match knows writes a name of the list (a new scheme fails the match until it is listed here too).
    #[test]
    fn the_names_are_the_schemes() {
        let name = |s: NumberingScheme| match s {
            NumberingScheme::PageBased => serde_json::to_value(s).expect("JSON"),
        };
        for n in NumberingScheme::NAMES {
            let s: NumberingScheme = serde_json::from_value(serde_json::json!(n)).expect("a scheme");
            assert_eq!(name(s), serde_json::json!(n));
        }
        let known = NumberingScheme::PageBased;
        assert!(
            NumberingScheme::NAMES
                .iter()
                .any(|n| name(known) == serde_json::json!(n)),
            "{known:?}"
        );
    }
}
