// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order the program gives the wires of a protective conductor's junctions (doc 08 §3.7): no device's clamp stands in
//! the middle of the chain while a terminal or a bar is joined to them.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ew_derive::layout::carries_earth;
use ew_derive::{PotentialPartition, Q};
use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{Connection, Endpoint, FunctionKind, IpDirection, Junction, JunctionStyle, PotentialType};

use crate::error::CmdError;
use crate::tx::TxBuilder;

/// Where an arm of a junction ends, in the order the arms of a chain take.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    /// At an interruption point.
    Elsewhere,
    /// At a terminal, a bar or an earth symbol.
    Holder,
    /// At the clamp of a device, which leads no earth on, or at a further junction, which may lead to some.
    Device,
}

/// The arms of a junction in their order, each with its end and the junction it ends at.
type Arms = Vec<(End, Id<Connection>, Option<Id<Junction>>)>;

/// The arms of `junction` ([`Arms`]).
fn arms_of(q: &Q, junction: Id<Junction>) -> Arms {
    let Some(j) = q.junctions().get(junction) else {
        return Arms::new();
    };
    let near = Endpoint::Junction(junction);
    let arm = |c: &Id<Connection>| {
        let wire = q.connections().get(*c);
        let far = wire.map(|w| if w.a == near { &w.b } else { &w.a });
        match far {
            Some(Endpoint::Junction(next)) => (End::Device, *c, Some(*next)),
            Some(Endpoint::Cp(f, _)) if carries_earth(q, *f) => (End::Holder, *c, None),
            Some(Endpoint::Cp(f, _))
                if (q.functions().get(*f)).is_some_and(|f| !matches!(f.kind, FunctionKind::Ip(_))) =>
            {
                (End::Device, *c, None)
            }
            _ => (End::Elsewhere, *c, None),
        }
    };
    j.sequence.iter().map(arm).collect()
}

/// The order of the arms of a junction that the earth comes in at over `feed` (at one of its own arms where there is none),
/// and whether it is a star; `None` where nothing needs an order.
fn ordered(arms: &Arms, feed: Option<Id<Connection>>, dot: bool) -> Option<(Vec<Id<Connection>>, bool)> {
    let count = |end: End| {
        (arms.iter())
            .filter(|(e, c, _)| *e == end && Some(*c) != feed)
            .count()
    };
    let devices = count(End::Device);
    let mut rest: Vec<(End, Id<Connection>)> = arms.iter().map(|(e, c, _)| (*e, *c)).collect();
    if devices == 0 && (feed.is_none() || feed == rest.first().map(|r| r.1)) {
        return None;
    }
    // What an interruption point leads to may be a device: it begins the chain, or a star has it where the chain begins
    // elsewhere.
    let star = dot || devices > 1 || feed.is_some() && devices == 1 && count(End::Elsewhere) > 0;
    if feed.is_some() || star {
        let first = match feed {
            Some(feed) => rest.iter().position(|(_, c)| *c == feed)?,
            None => rest.iter().position(|(e, _)| *e == End::Holder)?,
        };
        let first = rest.remove(first);
        rest.sort_by_key(|(e, _)| *e == End::Device);
        rest.insert(0, first);
    } else {
        rest.sort_by_key(|(e, _)| *e);
    }
    Some((rest.into_iter().map(|(_, c)| c).collect(), star))
}

/// The interruption-point arm of `junction` that brings the earth from another page, if any: whether it is an incoming
/// target IP, whether it already leads `sequence`, and its connection ID.
fn ip_entry(q: &Q, junction: Id<Junction>, arms: &Arms) -> Option<(bool, bool, Id<Connection>)> {
    let near = Endpoint::Junction(junction);
    arms.iter()
        .enumerate()
        .filter_map(|(i, (end, c, _))| {
            if *end != End::Elsewhere {
                return None;
            }
            let wire = q.connections().get(*c)?;
            let far = if wire.a == near { &wire.b } else { &wire.a };
            let Endpoint::Cp(f, _) = *far else { return None };
            let FunctionKind::Ip(ip) = &q.functions().get(f)?.kind else {
                return None;
            };
            Some((ip.direction == IpDirection::Target, i == 0, *c))
        })
        .min_by_key(|(target, first, c)| (!*target, !*first, *c))
}

/// Orders the wires at each junction of a protective conductor that one of `ends` is or is joined to by wires alone, once
/// a wire was drawn to it, from a terminal or a bar outward (or from an interruption point bringing the earth from a
/// terminal or a bar on another page): the one device last, or, where a chain would leave two, a star, drawn as a dot.
/// A junction on a protective conductor without a terminal, bar or earth symbol, or with a wiring a person chose, stays
/// as it is.
pub(crate) fn order_earth(tx: &mut TxBuilder<'_>, ends: &[Endpoint]) -> Result<(), CmdError> {
    for end in ends {
        let Endpoint::Junction(drawn) = *end else { continue };
        let q = Q::new(tx.planning_model()?);
        let Some(pot) = ew_derive::potential_id_at(&q, EndpointKey::Junction(drawn)) else {
            continue;
        };
        if ew_derive::final_type(&q, pot) != Some(PotentialType::Pe) {
            continue;
        }
        // The junctions joined to the one drawn at.
        let mut joined: BTreeMap<Id<Junction>, Arms> = BTreeMap::new();
        let mut at = vec![drawn];
        while let Some(id) = at.pop() {
            if let Entry::Vacant(new) = joined.entry(id) {
                at.extend(new.insert(arms_of(&q, id)).iter().filter_map(|a| a.2));
            }
        }
        // The earth comes in where a terminal feeds a junction already, else at the first that has one, else at an
        // interruption point that brings it from a terminal, bar or earth symbol on another page.
        let holds = |arms: &Arms| arms.iter().any(|a| a.0 == End::Holder);
        let feeds = |arms: &Arms| arms.first().is_some_and(|a| a.0 == End::Holder);
        let root = (joined.iter().filter(|(_, arms)| holds(arms)))
            .min_by_key(|(id, arms)| (!feeds(arms), **id))
            .map(|(id, _)| (*id, None))
            .or_else(|| {
                let has_holder = q
                    .get::<PotentialPartition>(())
                    .get(pot)
                    .is_some_and(|p| p.cps.iter().any(|cp| carries_earth(&q, cp.function)));
                if !has_holder {
                    return None;
                }
                joined
                    .iter()
                    .filter_map(|(id, arms)| ip_entry(&q, *id, arms).map(|(t, f, c)| (*id, t, f, c)))
                    .min_by_key(|(id, t, f, _)| (!*t, !*f, *id))
                    .map(|(id, _, _, c)| (id, Some(c)))
            });
        let Some((root, root_feed)) = root else { continue };
        let mut outward = VecDeque::from([(root, root_feed)]);
        let mut reached = BTreeSet::from([root]);
        let mut made: Vec<(Id<Junction>, Vec<Id<Connection>>, bool)> = Vec::new();
        while let Some((id, feed)) = outward.pop_front() {
            let arms = &joined[&id];
            for (_, arm, next) in arms {
                if let Some(next) = next.filter(|n| reached.insert(*n)) {
                    outward.push_back((next, Some(*arm)));
                }
            }
            let Some(j) = tx.get::<Junction>(id) else { continue };
            let dot = j.style == JunctionStyle::Dot;
            if j.wiring.is_some() || arms.len() < 3 {
                continue;
            }
            if let Some((sequence, star)) = ordered(arms, feed, dot)
                && (sequence != j.sequence || star != dot)
            {
                made.push((id, sequence, star));
            }
        }
        for (id, sequence, star) in made {
            tx.update::<Junction>(id, |j| {
                j.sequence = sequence;
                if star {
                    j.style = JunctionStyle::Dot;
                }
            })?;
            super::connection::point_bevels(tx, &[id])?;
        }
    }
    Ok(())
}
