// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The placements that follow a change of their device (doc 12 §3.3), in the transaction of the command that made
//! it: a part copy swapped for another, the part uses of devices changed, a strip grown by its terminals.

use super::*;

/// Where each part use of `was` is among `now`'s, the same device's uses before and after a step (doc 12 §3): an added
/// part by its number; a use without one to the same part the step numbered at its rank (a second use of a copy, doc 12
/// §2.3), else by its copy, then the rest of them in their order (a part replaced: the own part's new part, which is a
/// use without a number; another's also one the step numbered), so that a use that stays keeps its placement whatever
/// left or moved before it; `None` where it left. The one rule a member that names a use follows by: a placement here,
/// a module's `plc_module.part_use` in the channel instantiation.
pub(crate) fn followed(was: &[PartUse], now: &[PartUse]) -> Vec<Option<usize>> {
    // A number the step gave: no use carried it before.
    let given = |j: usize| {
        now[j]
            .added
            .is_some_and(|n| was.iter().all(|u| u.added != Some(n)))
    };
    let own = was.iter().position(|u| u.added.is_none());
    let same = |i: usize, j: usize| now[j].part.copy == was[i].part.copy;
    let steps: [&dyn Fn(usize, usize) -> bool; 4] = [
        &|i, j| was[i].added.is_some() && now[j].added == was[i].added,
        &|i, j| was[i].added.is_none() && i == j && given(j) && same(i, j),
        &|i, j| was[i].added.is_none() && now[j].added.is_none() && same(i, j),
        &|i, j| was[i].added.is_none() && (now[j].added.is_none() || (Some(i) != own && given(j))),
    ];
    let mut out = vec![None; was.len()];
    let mut taken = vec![false; now.len()];
    for step in steps {
        for (i, to) in out.iter_mut().enumerate() {
            if to.is_some() {
                continue;
            }
            if let Some(j) = (0..now.len()).find(|j| !taken[*j] && step(i, *j)) {
                *to = Some(j);
                taken[j] = true;
            }
        }
    }
    out
}

/// Each placement of `device` follows the part use it realised before the step (`ew_derive::layout::realised_index`
/// on the snapshot before the transaction: the one assignment of the device's placements to its part uses), whichever
/// command changed the device's part uses (Choose part, Remove part, `part.assign` in every mode, `fields.set` of
/// `parts`, a table import): where that use is now ([`followed`]: an added part by its number, a use without one by
/// its copy, else by its order among those left) holding another part or number, the placement names that part and
/// number. A placement
/// naming no part is the device's place and stays as it is (it realises the own part chosen again). The device's own
/// use gone and no use without a number left (its own part cleared), its placement stays, the device's place in the
/// cabinet, and names no part. Another use gone (an added part, a use without a number), its placement goes with it in
/// the same step, with a notice naming that use, so that no placement is left standing for a use the device no longer
/// has nor takes over another. A placement the step made, one of another device before it, and one that realised no use
/// before stay as they are. Whether one changed.
fn follow_uses(tx: &mut TxBuilder<'_>, device: Id<Device>) -> Result<bool, CmdError> {
    let Some(dev) = tx.get::<Device>(device) else {
        return Ok(false);
    };
    let base_model = tx.base_model().clone();
    let qb = Q::new(&base_model);
    let Some(was) = qb.devices().get(device).cloned() else {
        return Ok(false);
    };
    let to = followed(&was.parts, &dev.parts);
    let own = was.parts.iter().position(|u| u.added.is_none());
    let mut ids = tx.placements_of_device(device);
    ids.sort();
    let mut changed = false;
    for p in ids {
        let (Some(row), Some(before)) = (tx.get::<Placement>(p), qb.table::<Placement>().get(p).cloned())
        else {
            continue;
        };
        if before.device != device || before.part.is_none() {
            continue;
        }
        let Some(i) = ew_derive::layout::realised_index(&qb, &was, &before) else {
            continue;
        };
        match to[i] {
            Some(j) => {
                let to = dev.parts[j].clone();
                let other_copy = row.part.as_ref().is_some_and(|r| r.copy != to.part.copy);
                if other_copy || row.added != to.added {
                    tx.update::<Placement>(p, |pl| {
                        if other_copy {
                            pl.part = Some(to.part);
                        }
                        pl.added = to.added;
                    })?;
                    changed = true;
                }
            }
            // The device's own part cleared: its placement is the device's place, not the part's, and stays without a
            // part (it then realises the device's primary part where that has no added-part number).
            None if Some(i) == own && dev.own_part().is_none() => {
                if row.part.is_some() || row.added.is_some() {
                    tx.update::<Placement>(p, |pl| {
                        pl.part = None;
                        pl.added = None;
                    })?;
                    changed = true;
                }
            }
            None => {
                let gone = &was.parts[i];
                let name = ew_derive::layout::use_name(&qb, &was, &gone.part, gone.added);
                tx.delete((Kind::Placement, p.cast()))?;
                tx.notice(text!(
                    "notice-part-unplaced",
                    crate::words::device(tx, device),
                    name
                ));
                changed = true;
            }
        }
    }
    Ok(changed)
}

/// A placement whose extent along its rail a part change changed: its extent before and now.
type Changed = (Id<Placement>, RailExtent, RailExtent);

/// After the part uses of the devices `changed` changed in the transaction, whichever command changed them (doc 07
/// §3.3, §5.11; doc 12 §3.5; FR-LAY-007): each placement follows the part use it realised, to the part now in its
/// place, and goes with it, with a notice, where it left, the own part's placement excepted, which stays without a
/// part ([`follow_uses`]). On a rail, a placement whose part its
/// rail no longer takes (a cut-out part for a rail device) is
/// unplaced; one whose footprint changed keeps the edge towards the rail's start, and one that grew pushes the items
/// after it by the difference, by the cascade a growing strip uses: free space first, a locked item stops it, past the
/// rail's end the positions are written all the same (EW-LAY-010 says so), and a notice says by how much it grew and
/// why the rail cannot make room: what the rail has free after it, or the locked item, judged with the growths of the
/// placements before it on the same rail (two parts the rail has room for alone and not together). The changed
/// placements of one rail are laid in the rail's order before the step, so that a neighbour that grows too keeps the
/// place the push gave it, and an item whose part did not change between two that grow is pushed by the first and
/// pushes the second. A narrower part moves nothing else; a size unknown before or after moves nothing (as a strip of
/// unknown size pushes nothing). On a surface (a plate or a door), a placement moves its stored point so that its
/// footprint's middle stays (a strip keeps its stored start), reckoned from the snapshot before the step. Whether it
/// changed anything (idempotent over any number of
/// changed placements of one rail: a changed placement is read from the snapshot before the transaction and laid after
/// the item before it where that item stands moved, the others where the transaction holds them, so that a later pass
/// lays what the first laid).
pub(crate) fn follow_device_parts(tx: &mut TxBuilder<'_>, changed: &[Id<Device>]) -> Result<bool, CmdError> {
    let mut changed_any = false;
    for device in changed {
        changed_any |= follow_uses(tx, *device)?;
    }
    let base_model = tx.base_model().clone();
    let qb = Q::new(&base_model);
    let now_model = tx.planning_model()?.clone();
    let qn = Q::new(&now_model);
    // The part a placement stands for (`ew_derive::layout::realisation`): none for the device's own place without a
    // part, a strip among them, which stands on its rail by its terminals whatever part uses it is given.
    let mount = |q: &Q, part: Option<&PartRef>| -> Option<MountKind> {
        q.parts().get(part?.copy)?.item.mech.as_ref()?.mount_kind.clone()
    };
    let known = |q: &Q, p: Id<Placement>| {
        q.get::<PlacementGeometry>(p)
            .as_ref()
            .as_ref()
            .is_some_and(|g| !g.unknown)
    };
    // The placements whose extent along their rail changed, by rail: each with its extent before and now.
    let mut on_rails: BTreeMap<Id<Carrier>, Vec<Changed>> = BTreeMap::new();
    let mut writes: Vec<(Id<Placement>, Pose3)> = Vec::new();
    for device in changed {
        let (Some(dev), Some(was_dev)) = (
            tx.get::<Device>(*device).map(|d| (*d).clone()),
            qb.devices().get(*device).map(|d| (*d).clone()),
        ) else {
            continue;
        };
        for p in tx.placements_of_device(*device) {
            let (Some(row), Some(was)) = (
                tx.get::<Placement>(p).map(|r| (*r).clone()),
                qb.table::<Placement>().get(p).map(|r| (*r).clone()),
            ) else {
                continue;
            };
            let c = match row.carrier {
                CarrierRef::Carrier(c) => c,
                CarrierRef::Surface(_) => {
                    // On a face (in a door too), keep the footprint's middle when a part is chosen, removed,
                    // replaced or resized (doc 12 §3.5); a strip keeps its stored start. Reckoned from the base
                    // snapshot, so a second pass writes the exact same pose.
                    if row.carrier != was.carrier
                        || row.pose.q != was.pose.q
                        || (dev.aspects.strip.is_some() && row.part.is_none())
                    {
                        continue;
                    }
                    let (Some(gb), Some(gn)) = (
                        qb.get::<PlacementGeometry>(p).as_ref().as_ref().cloned(),
                        qn.get::<PlacementGeometry>(p).as_ref().as_ref().cloned(),
                    ) else {
                        continue;
                    };
                    let was_mid = (
                        (i128::from(gb.footprint.min().x.0) + i128::from(gb.footprint.max().x.0))
                            .div_euclid(2),
                        (i128::from(gb.footprint.min().y.0) + i128::from(gb.footprint.max().y.0))
                            .div_euclid(2),
                    );
                    // Signed span from the stored point to the opposite footprint corner (0 when unknown),
                    // independent of where the placement currently sits in the transaction.
                    let du = (i128::from(gn.footprint.min().x.0) + i128::from(gn.footprint.max().x.0))
                        - 2 * i128::from(row.pose.t[0].0);
                    let dv = (i128::from(gn.footprint.min().y.0) + i128::from(gn.footprint.max().y.0))
                        - 2 * i128::from(row.pose.t[1].0);
                    let (Ok(u), Ok(v)) = (
                        i64::try_from(was_mid.0 - du.div_euclid(2)),
                        i64::try_from(was_mid.1 - dv.div_euclid(2)),
                    ) else {
                        continue;
                    };
                    let pose = Pose3 {
                        t: [Nm(u), Nm(v), row.pose.t[2]],
                        q: row.pose.q,
                    };
                    if pose != row.pose {
                        writes.push((p, pose));
                    }
                    continue;
                }
                CarrierRef::Unknown(_) => continue,
            };
            let Some(CarrierParams::Rail(rail)) = tx.get::<Carrier>(c).map(|r| r.params.clone()) else {
                continue;
            };
            let part_now = ew_derive::layout::realisation(&qn, &dev, &row).part;
            let part_was = ew_derive::layout::realisation(&qb, &was_dev, &was).part;
            // A part the rail does not take leaves it: the device waits among the unplaced.
            let fits_now = fits_rail(mount(&qn, part_now.as_ref()).as_ref(), &rail.profile);
            let fitted = fits_rail(mount(&qb, part_was.as_ref()).as_ref(), &rail.profile);
            if fits_now == Fit::DoesNotFit && fitted != Fit::DoesNotFit {
                tx.delete((Kind::Placement, p.cast()))?;
                changed_any = true;
                continue;
            }
            if Quarter::of(row.pose.q) != Some(Quarter::NONE) || row.pose.q != was.pose.q {
                continue;
            }
            if !known(&qb, p) || !known(&qn, p) {
                continue;
            }
            let ext_was = rail_extent(&qb, &was_dev, part_was.as_ref(), false);
            let ext_now = rail_extent(&qn, &dev, part_now.as_ref(), false);
            if (ext_was.width, ext_was.clip) == (ext_now.width, ext_now.clip) {
                continue;
            }
            note_rail_reads(tx, c, &[&dev]);
            on_rails.entry(c).or_default().push((p, ext_was, ext_now));
        }
    }
    for (c, changed_here) in on_rails {
        let Some(axis) = tx.get::<Carrier>(c).and_then(|r| RailAxis::of(&r.path)) else {
            continue;
        };
        let before = rail_items(&qb, c);
        // The other items where the transaction holds them; the changed ones where they stood before it.
        let mut held = before.clone();
        in_transaction(tx, (&qb, &qn), changed_here[0].0, &mut held);
        let mut items: Vec<RailItem> = (held.iter().zip(&before))
            .map(|(h, b)| {
                let mine = changed_here.iter().any(|(p, _, _)| h.placement == Some(*p));
                if mine { *b } else { *h }
            })
            .collect();
        // The rail's order before the step: each item's rank in it, and the items by rank. The pushes run in it, so
        // that every pass of the normaliser reads the items in the same order, wherever an earlier pass left them.
        let mut by_rank: Vec<usize> = (0..before.len()).collect();
        by_rank.sort_by_key(|i| (before[*i].s0, before[*i].s1, before[*i].placement));
        let mut rank = vec![0; before.len()];
        for (r, i) in by_rank.iter().enumerate() {
            rank[*i] = r;
        }
        let mut order: Vec<&Changed> = changed_here.iter().collect();
        order.sort_by_key(|(p, _, _)| {
            let b = before.iter().find(|i| i.placement == Some(*p));
            (b.map(|i| (i.s0, i.s1)), *p)
        });
        // The pushes of an item that grew: the items after it, up to a locked one, which stops them.
        let push = |grown: RailItem, rest: &[RailItem]| match cascade(grown, rest, i128::MAX, true) {
            Ok(moves) => moves,
            Err(SnapError::Locked(Some(locked))) => {
                let stop = rest.iter().position(|i| i.placement == Some(locked)).unwrap_or(0);
                cascade(grown, &rest[..stop], i128::MAX, true).unwrap_or_default()
            }
            Err(_) => Vec::new(),
        };
        // Where the rail cannot make room is judged in rail order on one copy of the rail as it stood before the
        // transaction, each growth pushed there before the next is judged: every pass of the normaliser says the same,
        // and parts that grow together on one rail are judged together.
        let mut judged_rail = before.clone();
        for (p, was, now) in order {
            let Some(k) = items.iter().position(|i| i.placement == Some(*p)) else {
                continue;
            };
            // A changed item is read where it stood before the step; where the item before it stands moved (an earlier
            // pass pushed it), it stands after it as that push laid it, so that a later pass lays what the first did.
            if let Some(left) = rank[k].checked_sub(1).map(|r| by_rank[r]) {
                let l = items[left];
                let need = l.s1 + min_gap(&l, &items[k]);
                if l.s0 != before[left].s0 && items[k].s0 < need {
                    items[k].s1 += need - items[k].s0;
                    items[k].s0 = need;
                }
            }
            // The edge towards the rail's start stays where it is (pushed there by a neighbour that grew before it).
            let mine = items[k];
            let grown = RailItem {
                s1: mine.s0 + now.width,
                ..mine
            };
            items[k] = grown;
            let jk = judged_rail.iter().position(|i| i.placement == Some(*p));
            if let Some(jk) = jk {
                judged_rail[jk].s1 = judged_rail[jk].s0 + now.width;
            }
            if now.width <= was.width {
                continue;
            }
            let rest: Vec<RailItem> = by_rank[rank[k] + 1..].iter().map(|j| items[*j]).collect();
            // Where the rail cannot make room, the command says by how much and why (doc 07 §5.11): it grew by more
            // than the rail has free after it, or a locked item stands in the way. It pushes all the same.
            let wider = now.width - was.width;
            let judged = jk.map(|jk| {
                let base = judged_rail[jk];
                let mut after_base: Vec<RailItem> = (judged_rail.iter())
                    .filter(|i| i.placement != Some(*p) && i.s0 >= base.s0)
                    .copied()
                    .collect();
                after_base.sort_by_key(|i| (i.s0, i.s1, i.placement));
                let verdict = cascade(base, &after_base, axis.length, true);
                for (moved, s0) in push(base, &after_base) {
                    if let Some(i) = judged_rail.iter_mut().find(|i| i.placement == Some(moved)) {
                        i.s1 += s0 - i.s0;
                        i.s0 = s0;
                    }
                }
                verdict
            });
            // A placement by its device's tag, an added part's own by its part after it ("-102F1's AUX-W").
            let placed = |p: Id<Placement>| match qn.table::<Placement>().get(p) {
                Some(pl) => ew_derive::layout::placement_words(&qn, pl, placed_tag(tx, p)),
                None => placed_tag(tx, p),
            };
            let mm = |n| ew_l10n::TextArg::Measured(ew_derive::mm_exact(n));
            let short = match judged {
                Some(Err(SnapError::PastEnd { by, .. })) => Some(text!(
                    "notice-part-rail-short",
                    placed(*p),
                    mm(wider),
                    rail_in_sentence(&qb, c),
                    mm((wider - by).max(0))
                )),
                Some(Err(SnapError::Locked(Some(locked)))) => Some(text!(
                    "notice-part-rail-locked",
                    placed(*p),
                    mm(wider),
                    placed(locked),
                    rail_in_sentence(&qb, c)
                )),
                _ => None,
            };
            if let Some(t) = short {
                tx.notice(t);
            }
            for (moved, s0) in push(grown, &rest) {
                if let Some(i) = items.iter_mut().find(|i| i.placement == Some(moved)) {
                    i.s1 += s0 - i.s0;
                    i.s0 = s0;
                }
            }
        }
        // Each pose from where its item now starts: a changed placement's from its pose before the transaction and its
        // clip point's change, another's from where the transaction holds it.
        for (now, (h, b)) in items.iter().zip(held.iter().zip(&before)) {
            let Some(p) = now.placement else {
                continue;
            };
            let Some(row) = tx.get::<Placement>(p).map(|r| (*r).clone()) else {
                continue;
            };
            let s = match changed_here.iter().find(|(q, _, _)| *q == p) {
                Some((_, was, ext)) => {
                    let Some(base) = qb.table::<Placement>().get(p).map(|r| r.pose.t[0].0) else {
                        continue;
                    };
                    i128::from(base) + (now.s0 - b.s0) + (ext.clip - was.clip)
                }
                None if now.s0 != h.s0 => i128::from(row.pose.t[0].0) + (now.s0 - h.s0),
                None => continue,
            };
            let pose = rail_pose(tx, &axis, s, &row.pose)?;
            if pose != row.pose {
                writes.push((p, pose));
            }
        }
    }
    changed_any |= !writes.is_empty();
    move_neighbours(tx, writes)?;
    Ok(changed_any)
}

/// Doc 12 §3.3's push: after terminals were inserted into `strip`, each placement of the
/// strip as a whole on a rail (turned 0°) that grew shifts the items after it on the rail by the overlap, cascading
/// ([`cascade`] with the grown strip first), in the same transaction. The grown width is the strip's terminals as the
/// transaction holds them, side by side; the positions and the other strips' widths are the transaction's too
/// ([`in_transaction`]), so one command's pushes cascade from one another. A strip turned 180° grows left and
/// pushes the items before it, leftwards: the same cascade runs on the rail's coordinates mirrored
/// ([`cascade_mirrored`]), the gap between two strips being the bracket of the strip on the left in the real frame, as
/// EW-LAY-010 judges it; past the rail's start the positions are written all the same.
///
/// - Free space after the strip is used first; an item moves only as far as its minimum gap to its moved neighbour
///   requires (between two strips, the end bracket).
/// - A locked item stops the cascade: the items before it move, it and those after it stay, and EW-LAY-010 reports the
///   overlap. Past the rail's end the positions are written all the same, and EW-LAY-010 reports `bracket_outside`. The
///   command is never refused for the layout's sake.
/// - A strip whose footprint is unknown before or after (a terminal without a part or without a width and height)
///   pushes nothing, so `terminal.add`, which inserts terminals without a part, never pushes.
///
/// Whether it moved anything (a second run moves nothing: the items it pushed stand clear of the strip).
pub(crate) fn push_after_growth(tx: &mut TxBuilder<'_>, strip: Id<Device>) -> Result<bool, CmdError> {
    let now_model = tx.planning_model()?.clone();
    let qn = Q::new(&now_model);
    let Some((width, _)) = strip_size(&qn, strip) else {
        return Ok(false);
    };
    let base_model = tx.base_model().clone();
    let q = Q::new(&base_model);
    let mut writes = Vec::new();
    for p in tx.placements_of_device(strip) {
        let Some(row) = tx.get::<Placement>(p) else {
            continue;
        };
        let CarrierRef::Carrier(c) = row.carrier else {
            continue;
        };
        let known = q
            .get::<PlacementGeometry>(p)
            .as_ref()
            .as_ref()
            .is_some_and(|g| !g.unknown);
        let turned = match Quarter::of(row.pose.q) {
            Some(Quarter::NONE) => false,
            Some(Quarter::HALF) => true,
            _ => continue,
        };
        if row.part.is_some() || !known {
            continue;
        }
        let Some(axis) = tx.get::<Carrier>(c).and_then(|r| RailAxis::of(&r.path)) else {
            continue;
        };
        if let Some(d) = tx.get::<Device>(strip) {
            note_rail_reads(tx, c, &[d.as_ref()]);
        }
        let mut items = rail_items(&q, c);
        in_transaction(tx, (&q, &qn), p, &mut items);
        if turned {
            // The mirrored frame: `s` becomes `−s`, the pads swap sides, and the items before the strip come after it.
            for i in &mut items {
                *i = RailItem {
                    s0: -i.s1,
                    s1: -i.s0,
                    pad: [i.pad[1], i.pad[0]],
                    ..*i
                };
            }
        }
        items.sort_by_key(|i| (i.s0, i.s1, i.placement));
        let Some(k) = items.iter().position(|i| i.placement == Some(p)) else {
            continue;
        };
        let grown = RailItem {
            s1: items[k].s0 + width,
            ..items[k]
        };
        if grown.s1 <= items[k].s1 {
            continue;
        }
        // The rail's end (its start, mirrored) refuses nothing here: EW-LAY-010 reports it.
        let rest = &items[k + 1..];
        // Mirrored, the gaps stay the real frame's.
        let push = if turned { cascade_mirrored } else { cascade };
        let moves = match push(grown, rest, i128::MAX, true) {
            Ok(moves) => moves,
            Err(SnapError::Locked(Some(locked))) => {
                let stop = rest.iter().position(|i| i.placement == Some(locked)).unwrap_or(0);
                push(grown, &rest[..stop], i128::MAX, true).unwrap_or_default()
            }
            Err(_) => Vec::new(),
        };
        for (moved, s0) in moves {
            let (Some(pl), Some(old)) = (
                tx.get::<Placement>(moved),
                rest.iter().find(|i| i.placement == Some(moved)),
            ) else {
                continue;
            };
            // Mirrored, the item's real start moves by the opposite of its mirrored start's move.
            let by = if turned { old.s0 - s0 } else { s0 - old.s0 };
            let s = i128::from(pl.pose.t[0].0) + by;
            writes.push((moved, rail_pose(tx, &axis, s, &pl.pose)?));
        }
    }
    let moved = !writes.is_empty();
    move_neighbours(tx, writes)?;
    Ok(moved)
}

/// The rail's items (computed on the base snapshot `q`) where the transaction holds them, so that
/// a command that grows several strips cascades each push from the earlier ones: an item whose placement moved along
/// the rail (its turn unchanged) moves by as much, and another strip placed as a whole takes what it takes as the
/// transaction holds it (`qn`: its terminals and the accessories standing in it, [`strip_size`]), at its clip point (its
/// left end, turned 180° its right end). The placement `grown` keeps its width before the change, which its growth is
/// measured against.
fn in_transaction(tx: &TxBuilder<'_>, (q, qn): (&Q, &Q), grown: Id<Placement>, items: &mut [RailItem]) {
    let base = q.table::<Placement>();
    for i in items.iter_mut() {
        let Some(ip) = i.placement else {
            continue;
        };
        let (Some(now), Some(was)) = (tx.get::<Placement>(ip), base.get(ip)) else {
            continue;
        };
        if now.pose.q != was.pose.q {
            continue;
        }
        let by = i128::from(now.pose.t[0].0) - i128::from(was.pose.t[0].0);
        i.s0 = i.s0.saturating_add(by);
        i.s1 = i.s1.saturating_add(by);
        if ip == grown || !i.strip {
            continue;
        }
        let Some((w, _)) = strip_size(qn, now.device) else {
            continue;
        };
        match Quarter::of(now.pose.q) {
            Some(Quarter::NONE) => i.s1 = i.s0.saturating_add(w),
            Some(Quarter::HALF) => i.s0 = i.s1.saturating_sub(w),
            _ => {}
        }
    }
}
