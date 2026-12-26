// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `strip_bridges(strip)`: the terminal bridges of one strip, grouped (doc 08 §2.3, §6.5).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::{Id, Uuid};
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{BridgeKind, Connection, ConnectionKind, Device, Endpoint, PartRef};

use crate::potentials::{PotentialId, PotentialPartition};
use crate::query::{Policy, Query};
use crate::tag::DeviceTag;
use crate::{CpRef, Q};

/// One bridge of a strip: the bridge connections of one group (doc 08 §2.3: one bridge object per group).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BridgeGroup {
    /// The group number on the strip (`BridgeSpec.group`).
    pub group: u16,
    /// The bridge kind: the kind of the group's first connection in [`BridgeGroup::connections`] order (the
    /// specification does not reconcile mixed kinds; the first in printed order keeps the result independent of IDs,
    /// NFR-REL-07).
    pub kind: BridgeKind,
    /// The devices the group's connections end at, each once, in (`seq`, ID) order (a device without a terminal
    /// aspect first; a bridge joins terminals, so there is none in a well-formed project).
    pub terminals: Vec<Id<Device>>,
    /// The strip's terminals the bridge passes (doc 08 §6.5): those with a `seq` strictly between two it joins that it
    /// does not join, in `seq` order. Derived, never stored.
    pub passed: Vec<Id<Device>>,
    /// The level (deck, doc 08 §6.3) the bridge is at on each terminal it joins or passes: that of the connection point
    /// it ends on, 1 for a point without a level; it passes a terminal on the highest level it joins one at.
    pub levels: BTreeMap<Id<Device>, u8>,
    /// The group's connections in (lower `seq` of their terminal ends, ID) order.
    pub connections: Vec<Id<Connection>>,
    /// The carrier: the first connection of [`BridgeGroup::connections`] with a part
    /// (`overrides.wire_part`), else the first connection.
    pub carrier: Id<Connection>,
    /// The carrier's `overrides.wire_part`: the bridge's part, `None` when the group has none.
    pub part: Option<PartRef>,
}

impl BridgeGroup {
    /// Whether the bridge joins the terminal `t` at the level `level`: each deck of a block has a bridge of its own
    /// (doc 08 §6.3), so a terminal alone does not say which.
    pub fn joins(&self, t: Id<Device>, level: u8) -> bool {
        self.terminals.contains(&t) && self.levels.get(&t) == Some(&level)
    }

    /// Whether the bridge joins the terminal `t` at one of the levels a selection names of it ([`selected_decks`]).
    pub fn joins_any(&self, t: Id<Device>, levels: &BTreeSet<u8>) -> bool {
        self.terminals.contains(&t)
            && (levels.is_empty() || self.levels.get(&t).is_some_and(|l| levels.contains(l)))
    }

    /// The number of the terminal `t` at the level the bridge is at on it: a block's upper deck by its own number.
    pub fn designation(&self, q: &Q, t: Id<Device>) -> String {
        designation_at(q, t, self.levels.get(&t).copied())
    }

    /// The designations of the bridge's terminals as the papers, the messages and the window name a bridge that passes a
    /// terminal (doc 08 §6.5, "1 and 3, over 2"): those it joins but the last, joined by ", "; the last it joins; those
    /// it passes, joined by ", ". A text puts the words between them.
    pub fn designations(&self, q: &Q) -> (String, String, String) {
        designations(q, &self.terminals, &self.passed, &self.levels)
    }

    /// The potential the bridge joins: that of the points its connections end on.
    pub fn potential(&self, q: &Q) -> Option<PotentialId> {
        let partition = q.get::<PotentialPartition>(());
        let connections = q.connections();
        (self.connections.iter())
            .filter_map(|c| connections.get(*c))
            .flat_map(|c| [c.a.clone(), c.b.clone()])
            .find_map(|e| match e {
                Endpoint::Cp(f, i) => partition.potential_at(CpRef::new(f, i).key()).map(|p| p.id),
                _ => None,
            })
    }
}

/// The levels (decks, doc 08 §6.3) that the selected records `ids` name of each device, with any explicit row levels
/// `decks` (from rows of the Terminal strips table, drawn or not): a symbol names the level it draws, and a row level
/// names that level of its block while the block still carries that level. Empty for a block selected whole, by itself,
/// by its function or by a symbol of no level without a live explicit row level: it is on every level. The one answer
/// to which bridges of a block a selection means.
pub fn selected_decks(
    q: &Q,
    ids: impl IntoIterator<Item = Uuid>,
    decks: &BTreeMap<Uuid, BTreeSet<u8>>,
) -> BTreeMap<Id<Device>, BTreeSet<u8>> {
    let mut named: BTreeMap<Id<Device>, BTreeSet<Option<u8>>> = BTreeMap::new();
    for id in ids {
        let rep = q.reps().get(Id::from_uuid(id));
        let function = match &rep {
            Some(rep) => rep.functions.first().copied(),
            None => Some(Id::from_uuid(id)),
        };
        let device = match function.and_then(|f| q.functions().get(f)) {
            Some(function) => function.device,
            None => Some(Id::from_uuid(id)).filter(|d| q.devices().get(*d).is_some()),
        };
        if let Some(device) = device {
            let entry = named.entry(device).or_default();
            let live: Vec<u8> = decks
                .get(&device.as_uuid())
                .map(|explicit| {
                    let present = device_levels(q, device);
                    explicit
                        .iter()
                        .copied()
                        .filter(|l| present.contains(l))
                        .collect()
                })
                .unwrap_or_default();
            if !live.is_empty() {
                entry.extend(live.into_iter().map(Some));
            } else {
                entry.insert(rep.and_then(|rep| crate::rep_level(q, rep)));
            }
        }
    }
    let levels = |named: BTreeSet<Option<u8>>| match named.contains(&None) {
        true => BTreeSet::new(),
        false => named.into_iter().flatten().collect(),
    };
    named.into_iter().map(|(d, n)| (d, levels(n))).collect()
}

/// The levels (decks, doc 08 §6.3) that `device`'s functions carry on their connection points (1 for a CP without one).
fn device_levels(q: &Q, device: Id<Device>) -> BTreeSet<u8> {
    let mut out = BTreeSet::new();
    for f in q.idx().functions_of_device(device) {
        for cp in q.get::<crate::FunctionCps>(f).iter() {
            out.insert(cp.level.unwrap_or(1));
        }
    }
    out
}

/// [`BridgeGroup::designations`] of a bridge that is not made yet: over the terminals `at`, each at a level. `None` where
/// they are not terminals of one strip.
pub fn bridge_over(q: &Q, at: &BTreeMap<Id<Device>, u8>) -> Option<(String, String, String)> {
    let devices = q.devices();
    let mut found: Vec<(u32, Id<Device>)> = Vec::new();
    let mut strips: BTreeSet<Id<Device>> = BTreeSet::new();
    for t in at.keys() {
        let device = devices.get(*t)?;
        let terminal = device.aspects.terminal.as_ref()?;
        found.push((terminal.seq, *t));
        strips.insert(terminal.strip);
    }
    let [strip] = strips.into_iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    found.sort_unstable();
    let joined: Vec<Id<Device>> = found.into_iter().map(|(_, t)| t).collect();
    let passed = passed_by(q, strip, &joined);
    let mut levels = at.clone();
    at_highest(&mut levels, &passed);
    Some(designations(q, &joined, &passed, &levels))
}

/// The terminals of `strip` with a `seq` strictly between two of `joined` that are none of them, in `seq` order.
fn passed_by(q: &Q, strip: Id<Device>, joined: &[Id<Device>]) -> Vec<Id<Device>> {
    let devices = q.devices();
    let seq_of = |d: Id<Device>| Some(devices.get(d)?.aspects.terminal.as_ref()?.seq);
    let seqs: Vec<u32> = joined.iter().filter_map(|d| seq_of(*d)).collect();
    let (Some(lo), Some(hi)) = (seqs.iter().min(), seqs.iter().max()) else {
        return Vec::new();
    };
    let mut passed: Vec<(u32, Id<Device>)> = (q.idx().terminals_of_strip(strip))
        .filter(|t| !joined.contains(t))
        .filter_map(|t| Some((seq_of(t)?, t)))
        .filter(|(s, _)| lo < s && s < hi)
        .collect();
    passed.sort_unstable();
    passed.into_iter().map(|(_, t)| t).collect()
}

/// Puts the terminals `passed` on the highest of `levels`, those of the terminals a bridge joins.
fn at_highest(levels: &mut BTreeMap<Id<Device>, u8>, passed: &[Id<Device>]) {
    let level = levels.values().max().copied().unwrap_or(1);
    levels.extend(passed.iter().map(|t| (*t, level)));
}

/// The numbers of the terminals `joined` but the last, of the last, and of those `passed`, each at its level.
fn designations(
    q: &Q,
    joined: &[Id<Device>],
    passed: &[Id<Device>],
    levels: &BTreeMap<Id<Device>, u8>,
) -> (String, String, String) {
    let names = |v: &[Id<Device>]| -> Vec<String> {
        (v.iter())
            .map(|t| designation_at(q, *t, levels.get(t).copied()))
            .collect()
    };
    let mut joined = names(joined);
    let last = joined.pop().unwrap_or_default();
    (joined.join(", "), last, names(passed).join(", "))
}

/// The number of the terminal `t` at `level` ([`ew_schema::Terminal::level_designation`]); empty for a device that is no
/// terminal.
pub(crate) fn designation_at(q: &Q, t: Id<Device>, level: Option<u8>) -> String {
    (q.devices().get(t).as_ref())
        .and_then(|d| d.aspects.terminal.as_ref())
        .map(|a| a.level_designation(level).as_str().to_owned())
        .unwrap_or_default()
}

/// One bridge connection of a group: the lower seq of its terminal ends, its ID and the record.
type Member = (Option<u32>, Id<Connection>, Arc<Connection>);

/// `strip_bridges(strip)`: the bridges of a strip, in group order.
///
/// A bridge connection (`ConnectionKind::Bridge`) belongs to the strip of its first terminal end, `a` then `b`
/// (an end whose function's device has a terminal aspect). The strip's bridge connections are found from its
/// terminals' connected CPs and grouped by `BridgeSpec.group`; each group is a [`BridgeGroup`]. A strip without
/// terminals, a missing device and a device without bridges have none. The result does not depend on a hash
/// order (NFR-REL-07).
#[derive(Debug)]
pub struct StripBridges;

impl Query for StripBridges {
    type Key = Id<Device>;
    type Value = Vec<BridgeGroup>;
    const FAMILY: &'static str = "strip_bridges";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<BridgeGroup>> {
        let strip = *key;
        let devices = q.devices();
        let functions = q.functions();
        let connections = q.connections();
        let seq_of = |d: Id<Device>| {
            devices
                .get(d)
                .and_then(|x| x.aspects.terminal.as_ref())
                .map(|t| t.seq)
        };
        let terminal_end = |e: &Endpoint| -> Option<(Id<Device>, Id<Device>, u32)> {
            let Endpoint::Cp(f, _) = e else { return None };
            let d = functions.get(*f)?.device?;
            let t = devices.get(d)?.aspects.terminal.as_ref()?;
            Some((d, t.strip, t.seq))
        };
        let end_device = |e: &Endpoint| -> Option<Id<Device>> {
            match e {
                Endpoint::Cp(f, _) => functions.get(*f)?.device,
                _ => None,
            }
        };
        let end_level = |e: &Endpoint| -> u8 {
            match e {
                Endpoint::Cp(f, i) => crate::cp_level(q, *f, *i),
                _ => 1,
            }
        };

        // The strip's bridge connections, each once.
        let mut found: BTreeSet<Id<Connection>> = BTreeSet::new();
        for t in q.idx().terminals_of_strip(strip) {
            for f in q.idx().functions_of_device(t) {
                for (_, at) in q.idx().connected_cps_of_function(f) {
                    found.extend(at);
                }
            }
        }

        let mut groups: BTreeMap<u16, Vec<Member>> = BTreeMap::new();
        for id in found {
            let Some(c) = connections.get(id) else { continue };
            let ConnectionKind::Bridge(spec) = &c.kind else {
                continue;
            };
            let ends = [terminal_end(&c.a), terminal_end(&c.b)];
            let Some(owner) = ends.iter().flatten().map(|(_, s, _)| *s).next() else {
                continue;
            };
            if owner != strip {
                continue;
            }
            let lower = ends.iter().flatten().map(|(_, _, seq)| *seq).min();
            groups
                .entry(spec.group)
                .or_default()
                .push((lower, id, Arc::clone(c)));
        }

        let out = groups
            .into_iter()
            .filter_map(|(group, mut members)| {
                members.sort_by_key(|(lower, id, _)| (*lower, *id));
                let kind = members.first().and_then(|(_, _, c)| match &c.kind {
                    ConnectionKind::Bridge(spec) => Some(spec.kind.clone()),
                    _ => None,
                })?;
                let mut terminals: Vec<Id<Device>> = Vec::new();
                let mut levels: BTreeMap<Id<Device>, u8> = BTreeMap::new();
                for e in members.iter().flat_map(|(_, _, c)| [&c.a, &c.b]) {
                    let Some(d) = end_device(e) else { continue };
                    if !terminals.contains(&d) {
                        terminals.push(d);
                        levels.insert(d, end_level(e));
                    }
                }
                terminals.sort_by_key(|d| (seq_of(*d), *d));
                let passed = passed_by(q, strip, &terminals);
                at_highest(&mut levels, &passed);
                let (_, first, _) = members.first()?;
                let carrier = members
                    .iter()
                    .find(|(_, _, c)| c.overrides.wire_part.is_some())
                    .map_or(*first, |(_, id, _)| *id);
                let part = members
                    .iter()
                    .find(|(_, id, _)| *id == carrier)
                    .and_then(|(_, _, c)| c.overrides.wire_part.clone());
                Some(BridgeGroup {
                    group,
                    kind,
                    terminals,
                    passed,
                    levels,
                    connections: members.iter().map(|(_, id, _)| *id).collect(),
                    carrier,
                    part,
                })
            })
            .collect();
        Arc::new(out)
    }
}

/// Every bridge group of the project with its label `BR<n>` and its strip: the
/// [`StripBridges`] of every strip that a terminal names, numbered over the strips in natural order of the strip
/// tag, then group number, then strip ID.
pub fn bridge_groups(q: &Q) -> Vec<(String, Id<Device>, BridgeGroup)> {
    let strips: BTreeSet<Id<Device>> = q
        .devices()
        .iter()
        .filter_map(|(_, d)| d.aspects.terminal.as_ref().map(|t| t.strip))
        .collect();
    let mut ordered: Vec<(NaturalKey, u16, Id<Device>, BridgeGroup)> = Vec::new();
    for strip in strips {
        let groups = q.get::<StripBridges>(strip);
        if groups.is_empty() {
            continue;
        }
        let key = natural_key(
            q.get::<DeviceTag>(strip)
                .as_ref()
                .as_ref()
                .map_or("", |t| t.full.as_str()),
        );
        for g in groups.iter() {
            ordered.push((key.clone(), g.group, strip, g.clone()));
        }
    }
    ordered.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    ordered
        .into_iter()
        .enumerate()
        .map(|(i, (_, _, strip, g))| (format!("BR{}", i + 1), strip, g))
        .collect()
}
