// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `stale_hole_choices` (doc 12 §2.2, doc 12 §10.6): the hole choices that answer their owner's pattern
//! by index go when the pattern changes, whichever command changed it. A placement's choice that names its part's hole
//! (`HoleChoice::hole`) is no such choice: it stays on that hole, or applies to none and EW-LAY-017 says so.
//!
//! - **Trigger.** A placement whose realised part (`ew_derive::layout::realisation`) has other holes than in the base snapshot, by the part's `mech.holes`: the placement or its device changed, or
//!   the part's copy changed (Front view and holes saved on an own part, a library update replacing the copy), the
//!   base copy read from the base snapshot; a carrier whose pieces, as they are cut, have other lengths, by its own
//!   change (a lengthened rail gets another fixing hole) or because another duct meets it now or no longer does; the
//!   project's Rail fixing or Duct fixing (doc 12 §10.3). A moved placement or carrier keeps its choices.
//! - **Effect.** The triggered placement's choices without a named hole and the choices of a carrier with other pieces
//!   go; of a changed fixing, a carrier's choice goes where the hole at its index no longer stands where it stood. The
//!   outcome says how many went and on which rails and ducts, so that a hole moved or left out never lands on another
//!   fixing hole in silence.
//!
//! Idempotent: an owner without such choices is left alone.

use ew_ids::Id;
use ew_schema::{Carrier, Device, HoleChoice, Kind, LibCopy, Part, PartHole, Placement};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `stale_hole_choices`.
#[derive(Clone, Copy, Debug, Default)]
pub struct StaleHoleChoices;

impl Normaliser for StaleHoleChoices {
    fn id(&self) -> &'static str {
        "stale_hole_choices"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut stale: Vec<Id<Placement>> = Vec::new();
        let mut placements: Vec<Id<Placement>> = tx
            .changed_of(Kind::Placement)
            .iter()
            .map(|k| k.1.cast())
            .collect();
        for key in tx.changed_of(Kind::Device) {
            let device: Id<Device> = key.1.cast();
            placements.extend(
                tx.iter::<Placement>()
                    .iter()
                    .filter(|p| p.device == device)
                    .map(|p| p.id),
            );
        }
        // A part copy whose holes may have changed: every placement with choices may realise it.
        if !tx.changed_of(Kind::Part).is_empty() {
            placements.extend(
                tx.iter::<Placement>()
                    .iter()
                    .filter(|p| !p.hole_choices.is_empty())
                    .map(|p| p.id),
            );
        }
        placements.sort();
        placements.dedup();
        for p in placements {
            let Some(now) = tx.get::<Placement>(p) else {
                continue;
            };
            if !now.hole_choices.iter().any(|c| c.hole.is_none()) {
                continue;
            }
            let before = tx
                .base_row(&(Kind::Placement, p.cast()))
                .and_then(|r| r.get::<Placement>().cloned());
            let pattern_now = pattern(tx, &now, false);
            let pattern_before = before.as_ref().map(|b| pattern(tx, b, true));
            if pattern_before.is_some_and(|b| b != pattern_now) {
                stale.push(p);
            }
        }
        let mut changed = false;
        for p in stale {
            tx.update::<Placement>(p, |x| x.hole_choices.retain(|c: &HoleChoice| c.hole.is_some()))?;
            changed = true;
        }
        changed |= fixings_moved(tx)?;
        Ok(changed)
    }
}

/// The choices of the rails and ducts whose fixing holes moved, whether the carrier itself, another duct or the
/// project's settings changed. While a carrier's pieces are cut to the same lengths its choices stay, wherever it went;
/// with pieces of other lengths they all go. A changed fixing leaves a choice whose hole stands where it stood along the
/// carrier. The notice says how many went on which carriers. Whether one went.
fn fixings_moved(tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
    let (before, now) = (&tx.base_model().project().settings, &tx.project().settings);
    let fixing = before.workshop.rail_fixing != now.workshop.rail_fixing
        || before.workshop.duct_fixing != now.workshop.duct_fixing;
    let mut chosen = tx.iter::<Carrier>();
    chosen.retain(|c| !c.hole_choices.is_empty());
    if (tx.changed_of(Kind::Carrier).is_empty() && !fixing) || chosen.is_empty() {
        return Ok(false);
    }
    let now_model = tx.planning_model()?.clone();
    let (q, q_now) = (ew_derive::Q::new(tx.base_model()), ew_derive::Q::new(&now_model));
    let (mut went, mut on) = (0usize, Vec::new());
    for c in chosen {
        if !q.table::<Carrier>().contains(c.id) {
            continue;
        }
        let same_pieces = pieces(&q, c.id) == pieces(&q_now, c.id);
        if same_pieces && !fixing {
            continue;
        }
        let (was, is) = (along(&q, c.id), along(&q_now, c.id));
        let kept: Vec<HoleChoice> = c
            .hole_choices
            .iter()
            .filter(|h| {
                let i = usize::from(h.index);
                same_pieces && was.get(i).is_some_and(|w| is.get(i) == Some(w))
            })
            .cloned()
            .collect();
        if kept.len() == c.hole_choices.len() {
            continue;
        }
        went += c.hole_choices.len() - kept.len();
        on.extend(
            ew_derive::layout::carrier_label(&q_now, c.id)
                .map(|l| ew_derive::text::carrier_in_sentence(l).into()),
        );
        tx.update::<Carrier>(c.id, move |x| x.hole_choices = kept)?;
    }
    if went == 0 {
        return Ok(false);
    }
    let on = crate::words::and_list(on);
    tx.notice(if went == 1 {
        text!("notice-lost-fixing-choice", on)
    } else {
        text!("notice-lost-fixing-choices", on, went.to_string())
    });
    Ok(true)
}

/// How far each fixing hole of a carrier stands from its start, across plus along: the same wherever the carrier is.
fn along(q: &ew_derive::Q, c: Id<Carrier>) -> Vec<i128> {
    let geom = q.get::<ew_derive::layout::CarrierGeometry>(c);
    let Some([start, _]) = geom.as_ref().as_ref().and_then(|g| g.pieces.first()) else {
        return Vec::new();
    };
    ew_derive::layout::carrier_fixings(q, c)
        .into_iter()
        .map(|(at, _)| {
            (i128::from(at.x.0) - i128::from(start.x.0)).abs()
                + (i128::from(at.y.0) - i128::from(start.y.0)).abs()
        })
        .collect()
}

/// The holes of the part a placement stands for (`ew_derive::layout::realisation`: none for the device's own place
/// without a part); read from the base snapshot with `base`.
fn pattern(tx: &TxBuilder<'_>, p: &Placement, base: bool) -> Vec<PartHole> {
    let realised = if base {
        let q = ew_derive::Q::new(tx.base_model());
        (q.devices().get(p.device)).and_then(|d| ew_derive::layout::realisation(&q, d, p).part)
    } else {
        (tx.get::<Device>(p.device)).and_then(|d| crate::commands::layout::realised_in_tx(tx, &d, p).part)
    };
    // A copy as it is now, or as the base snapshot holds it.
    let copy_of = |copy: Id<Part>| {
        if base {
            tx.base_row(&(Kind::Part, copy.cast()))
                .and_then(|r| r.get::<LibCopy<Part>>().cloned())
        } else {
            tx.get::<LibCopy<Part>>(copy)
        }
    };
    let holes = |copy: Id<Part>| copy_of(copy).and_then(|c| c.item.mech.clone()).map(|m| m.holes);
    realised.and_then(|r| holes(r.copy)).unwrap_or_default()
}

/// The lengths of a carrier's pieces as they are cut, along the axes.
fn pieces(q: &ew_derive::Q, c: Id<Carrier>) -> Vec<i128> {
    let geom = q.get::<ew_derive::layout::CarrierGeometry>(c);
    (geom.as_ref().iter())
        .flat_map(|g| &g.pieces)
        .map(|[a, b]| {
            let dx = (i128::from(b.x.0) - i128::from(a.x.0)).abs();
            let dy = (i128::from(b.y.0) - i128::from(a.y.0)).abs();
            dx.max(dy)
        })
        .collect()
}
