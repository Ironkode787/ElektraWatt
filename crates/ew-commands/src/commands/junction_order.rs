// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order, the style and the bevel the program gives a junction that a command makes or draws a wire to
//! ([`settle_junctions`]): the drawn order (doc 08 §3.2), and on a protective conductor no device's clamp in the middle
//! of the chain while a terminal or a bar is joined to it (doc 08 §3.7).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use ew_derive::layout::carries_earth;
use ew_derive::{PotentialPartition, Q};
use ew_ids::Id;
use ew_model::{EndpointKey, Entity};
use ew_schema::{Connection, Endpoint, FunctionKind, IpDirection, Junction, JunctionStyle, PotentialType};

use super::connection::{arm_step, point_bevels, square};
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

/// Junctions, each with the order of its wires and whether it is a star.
type Orders = BTreeMap<Id<Junction>, (Vec<Id<Connection>>, bool)>;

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

/// The order the drawing shows from the source (doc 08 §3.2), where `j` does not have it: a branch square to a line that
/// runs on comes before the rest of that line, so that taps along one line are wired in the order they stand on it.
fn drawn_order(
    j: &Junction,
    wire: impl Fn(Id<Connection>) -> Option<Arc<Connection>>,
) -> Option<Vec<Id<Connection>>> {
    let [feed, rest, branch] = j.sequence[..] else {
        return None;
    };
    let step = |c| arm_step(j, &*wire(c)?);
    let (f, r, b) = (step(feed)?, step(rest)?, step(branch)?);
    (!square(f, r) && square(f, b)).then(|| vec![feed, branch, rest])
}

/// The junctions joined by wires alone to `drawn` that do not stand in the order a protective conductor asks, each with
/// that order and whether it is a star: from a terminal or a bar outward (or from an interruption point that brings the
/// earth from one on another page) the one device last, or, where a chain would leave two, a star. A wiring a person
/// chose stays. `None` where this order says nothing: another conductor, or no terminal, bar or earth symbol on it.
fn earth_orders(q: &Q, drawn: Id<Junction>) -> Option<Orders> {
    let pot = ew_derive::potential_id_at(q, EndpointKey::Junction(drawn))?;
    if ew_derive::final_type(q, pot) != Some(PotentialType::Pe) {
        return None;
    }
    // The junctions joined to the one drawn at.
    let mut joined: BTreeMap<Id<Junction>, Arms> = BTreeMap::new();
    let mut at = vec![drawn];
    while let Some(id) = at.pop() {
        if let Entry::Vacant(new) = joined.entry(id) {
            at.extend(new.insert(arms_of(q, id)).iter().filter_map(|a| a.2));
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
                .is_some_and(|p| p.cps.iter().any(|cp| carries_earth(q, cp.function)));
            if !has_holder {
                return None;
            }
            joined
                .iter()
                .filter_map(|(id, arms)| ip_entry(q, *id, arms).map(|(t, f, c)| (*id, t, f, c)))
                .min_by_key(|(id, t, f, _)| (!*t, !*f, *id))
                .map(|(id, _, _, c)| (id, Some(c)))
        });
    let (root, root_feed) = root?;
    let mut outward = VecDeque::from([(root, root_feed)]);
    let mut reached = BTreeSet::from([root]);
    let mut out = Orders::new();
    while let Some((id, feed)) = outward.pop_front() {
        let arms = &joined[&id];
        for (_, arm, next) in arms {
            if let Some(next) = next.filter(|n| reached.insert(*n)) {
                outward.push_back((next, Some(*arm)));
            }
        }
        let Some(j) = q.junctions().get(id) else { continue };
        let dot = j.style == JunctionStyle::Dot;
        if j.wiring.is_some() || arms.len() < 3 {
            continue;
        }
        if let Some((sequence, star)) = ordered(arms, feed, dot)
            && (sequence != j.sequence || star != dot)
        {
            out.insert(id, (sequence, star));
        }
    }
    Some(out)
}

/// Whether `junction` stood before this command in another order than the program gives: a person ordered it, or an
/// earlier version made it, and it stays.
fn ordered_by_hand(tx: &TxBuilder<'_>, junction: Id<Junction>) -> bool {
    let Some(j) = tx
        .base_row(&Junction::key(junction))
        .and_then(|r| r.get::<Junction>().cloned())
    else {
        return false;
    };
    match earth_orders(&Q::new(tx.base_model()), junction) {
        Some(orders) => orders.contains_key(&junction),
        None => {
            let wire = |c| tx.base_row(&Connection::key(c))?.get::<Connection>().cloned();
            drawn_order(&j, wire).is_some()
        }
    }
}

/// Settles the junctions of a command once its wires have their routes, the one answer to the order, the style and the
/// bevel of a junction: each of `made` takes the drawn order ([`drawn_order`]); then those that `ends`, the ends of the
/// wires drawn, are or are joined to take the order of a protective conductor ([`earth_orders`]), a star as a dot, unless
/// a person ordered them ([`ordered_by_hand`]); then the bevels point as the routes and the orders ask.
pub(super) fn settle_junctions(
    tx: &mut TxBuilder<'_>,
    made: &[Id<Junction>],
    ends: &[Endpoint],
) -> Result<(), CmdError> {
    let mut settled = made.to_vec();
    for id in made {
        let order = (tx.get::<Junction>(*id)).and_then(|j| drawn_order(&j, |c| tx.get::<Connection>(c)));
        if let Some(sequence) = order {
            tx.update::<Junction>(*id, |j| j.sequence = sequence)?;
        }
    }
    for end in ends {
        let Endpoint::Junction(drawn) = *end else { continue };
        let orders = earth_orders(&Q::new(tx.planning_model()?), drawn);
        for (id, (sequence, star)) in orders.into_iter().flatten() {
            if ordered_by_hand(tx, id) {
                continue;
            }
            tx.update::<Junction>(id, |j| {
                j.sequence = sequence;
                if star {
                    j.style = JunctionStyle::Dot;
                }
            })?;
            settled.push(id);
        }
    }
    point_bevels(tx, &settled)
}
