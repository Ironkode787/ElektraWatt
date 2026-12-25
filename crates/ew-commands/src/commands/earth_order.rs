// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order the program gives the wires of a protective conductor's junction (doc 08 §3.7): no device's clamp stands in
//! the middle of the chain while one of the wires ends at a terminal or a bar.

use ew_derive::Q;
use ew_derive::layout::carries_earth;
use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{Connection, Endpoint, FunctionKind, Junction, JunctionStyle, PotentialType};

use crate::error::CmdError;
use crate::tx::TxBuilder;

/// Where an arm of a junction ends, in the order the arms of a chain take.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    /// At an interruption point or another junction.
    Elsewhere,
    /// At a terminal, a bar or an earth symbol.
    Holder,
    /// At the clamp of a device, which leads no earth on.
    Device,
}

fn end_of(q: &Q, junction: Id<Junction>, arm: Id<Connection>) -> End {
    let far = q.connections().get(arm).map(|c| {
        if c.a == Endpoint::Junction(junction) {
            c.b.clone()
        } else {
            c.a.clone()
        }
    });
    match far {
        Some(Endpoint::Cp(f, _)) if carries_earth(q, f) => End::Holder,
        Some(Endpoint::Cp(f, _))
            if (q.functions().get(f)).is_some_and(|f| !matches!(f.kind, FunctionKind::Ip(_))) =>
        {
            End::Device
        }
        _ => End::Elsewhere,
    }
}

/// Orders the wires at each of `ends` that is a junction of a protective conductor, once a wire was drawn to it: the one
/// device last, or, where a chain would leave two, a star from the terminal, drawn as a dot. A junction without a
/// terminal or a bar, or with a wiring a person chose, stays as it is.
pub(crate) fn order_earth(tx: &mut TxBuilder<'_>, ends: &[Endpoint]) -> Result<(), CmdError> {
    for end in ends {
        let Endpoint::Junction(id) = *end else { continue };
        let Some(j) = tx.get::<Junction>(id) else { continue };
        if j.wiring.is_some() || j.sequence.len() < 3 {
            continue;
        }
        let q = Q::new(tx.planning_model()?);
        let arms: Vec<(End, Id<Connection>)> =
            (j.sequence.iter()).map(|c| (end_of(&q, id, *c), *c)).collect();
        let devices = arms.iter().filter(|(e, _)| *e == End::Device).count();
        let Some(holder) = arms.iter().position(|(e, _)| *e == End::Holder) else {
            continue;
        };
        let earth = || {
            let p = ew_derive::potential_id_at(&q, EndpointKey::Junction(id))?;
            ew_derive::final_type(&q, p)
        };
        if devices == 0 || earth() != Some(PotentialType::Pe) {
            continue;
        }
        let star = devices > 1 || j.style == JunctionStyle::Dot;
        let mut arms = arms;
        if star {
            let first = arms.remove(holder);
            arms.sort_by_key(|(e, _)| *e == End::Device);
            arms.insert(0, first);
        } else {
            arms.sort_by_key(|(e, _)| *e);
        }
        let sequence: Vec<Id<Connection>> = arms.into_iter().map(|(_, c)| c).collect();
        if sequence == j.sequence && (!star || j.style == JunctionStyle::Dot) {
            continue;
        }
        tx.update::<Junction>(id, |j| {
            j.sequence = sequence;
            if star {
                j.style = JunctionStyle::Dot;
            }
        })?;
        super::connection::point_bevels(tx, &[id])?;
    }
    Ok(())
}
