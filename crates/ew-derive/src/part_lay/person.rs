// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A person's part laid over the one held (doc 14 §5.2.3 rule 10): it stands whole, but for the pieces something is
//! attached to that it would leave without their pin (rule 8).

use super::*;

pub(super) fn lay(held: &Part, new: &Part, used: &[UsedPin], defs: Defs<'_>) -> Laid {
    let (ours, theirs) = (read(held, defs), read(new, defs));
    let same = same_pin(held, new);
    let pair = pair_pieces(&ours, &theirs, &same, &|_| false);
    let mut pins = same_pins(held, new);
    // A pin is another one only between pieces that may be one: an equal index is none from an NC to an NO.
    pins.retain(|was, now| {
        let x = ours.iter().find(|p| p.has(*was));
        let y = theirs.iter().find(|p| p.has(*now));
        x.zip(y).is_none_or(|(x, y)| may_be_one(x, y))
    });
    let mut lines = Vec::new();
    // Rule 8: the held pieces that stay whole, and the new ones that would share a pin with one.
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    let mut out: BTreeSet<usize> = BTreeSet::new();
    let loses = |u: &UsedPin, k: usize| {
        let Some(m) = pair[k] else { return true };
        let old = ends(held, k, ours[k].def.as_ref());
        // A bare box whose held part named no pins yet keeps its names on the box; `pin_moves` pairs them by name and
        // refuses if a wired pin is missing.
        if ours[k].is_box() && old.is_empty() {
            return false;
        }
        let now = ends(new, m, theirs[m].def.as_ref());
        let one = same_item(&ours[k].entry.fndef, &theirs[m].entry.fndef);
        let to = follow_ends(&old, &now, one);
        let at = |e: &End| e.idx == u.end || e.pin.is_some() && e.pin == u.pin;
        !(old.iter().zip(&to)).any(|(e, to)| at(e) && to.is_some())
    };
    for u in used {
        let Some(k) = u.piece.filter(|k| *k < ours.len() && !kept.contains(k)) else {
            continue;
        };
        if loses(u, k) {
            kept.insert(k);
            lines.push(LayLine::InUse {
                piece: Some(ours[k].laid()),
                used: Box::new(u.clone()),
            });
        }
    }
    // The new indices of the pins of the kept pieces, and whether new piece `m` has one of them.
    let new_pins_of = |kept: &BTreeSet<usize>| -> BTreeSet<u16> {
        let held = kept.iter().flat_map(|k| ours[*k].pins.iter());
        held.filter_map(|(i, _)| pins.get(&(*i)?).copied()).collect()
    };
    let has_one = |m: usize, of_kept: &BTreeSet<u16>| {
        theirs[m]
            .pins
            .iter()
            .any(|(i, _)| i.is_some_and(|i| of_kept.contains(&i)))
    };
    loop {
        let of_kept = new_pins_of(&kept);
        let shares = |m: &usize| {
            !kept.iter().any(|k| pair[*k] == Some(*m))
                && !out.contains(m)
                && !theirs[*m].has_every()
                && has_one(*m, &of_kept)
        };
        let Some(m) = (0..theirs.len()).find(shares) else {
            break;
        };
        match pair.iter().position(|p| *p == Some(m)) {
            Some(k) => kept.insert(k),
            None => out.insert(m),
        };
    }

    // The pieces he gave other pins.
    for (k, m) in pair.iter().enumerate().filter_map(|(k, m)| Some((k, (*m)?))) {
        let was: Vec<Option<u16>> = (ours[k].entry.cps.iter()).map(|i| pins.get(i).copied()).collect();
        let now = &theirs[m].entry.cps;
        if !kept.contains(&k) && !(was.len() == now.len() && was.iter().zip(now).all(|(a, b)| *a == Some(*b)))
        {
            lines.push(LayLine::HasPins {
                piece: ours[k].laid(),
                pins: theirs[m].names(),
            });
        }
    }

    let mut part = new.clone();
    let mut pattern_now: BTreeMap<u16, CpData> = new.cp_pattern.iter().map(|c| (c.idx, c.clone())).collect();
    let mut template: Vec<TemplateFn> = new.function_template.clone();
    let mut back: BTreeSet<u16> = (kept.iter())
        .flat_map(|k| ours[*k].pins.iter().filter_map(|(i, _)| *i))
        .collect();
    // A pin in use of no piece.
    for u in used.iter().filter(|u| u.piece.is_none()) {
        if let Some(i) = u.pin.filter(|i| !pins.contains_key(i) && !back.contains(i)) {
            back.insert(i);
            lines.push(LayLine::InUse {
                piece: None,
                used: Box::new(u.clone()),
            });
        }
    }
    for idx in &back {
        let at = pins.get(idx).copied();
        if at == Some(*idx) {
            continue;
        }
        // Another pin stands at its index: it takes the next free one, and its piece follows it.
        if let Some(other) = pattern_now.remove(idx) {
            let free = pattern_now
                .keys()
                .chain(&back)
                .max()
                .map_or(0, |i| i.saturating_add(1));
            pattern_now.insert(free, CpData { idx: free, ..other });
            for i in template
                .iter_mut()
                .flat_map(|t| t.cps.iter_mut())
                .filter(|i| *i == idx)
            {
                *i = free;
            }
        }
        if let Some(c) = held.cp_pattern.iter().find(|c| c.idx == *idx) {
            pattern_now.insert(*idx, c.clone());
        }
        if let Some(at) = at {
            pattern_now.remove(&at);
        }
    }
    // Each new piece in its place, a kept one in the place of what it became, which comes beside it where its pins are
    // all others; one that went stays at its own.
    let of_kept = new_pins_of(&kept);
    let mut placed: Vec<(TemplateFn, Option<usize>)> = Vec::new();
    for (m, entry) in template.into_iter().enumerate() {
        let k = pair.iter().position(|p| *p == Some(m));
        match k.filter(|k| kept.contains(k)) {
            Some(k) => {
                placed.push((ours[k].entry.clone(), Some(k)));
                let own_pins = theirs[m].pins.iter().any(|(i, _)| i.is_some());
                if own_pins && !theirs[m].has_every() && !has_one(m, &of_kept) {
                    placed.push((entry, None));
                }
            }
            None if out.contains(&m) => {}
            None => placed.push((entry, k)),
        }
    }
    for k in kept.iter().filter(|k| pair[**k].is_none()) {
        placed.insert((*k).min(placed.len()), (ours[*k].entry.clone(), Some(*k)));
    }
    // One main piece: his, else the held one.
    let is_kept = |k: &Option<usize>| k.is_some_and(|k| kept.contains(&k));
    if placed.iter().filter(|(t, _)| t.main).count() > 1 {
        for (t, _) in placed.iter_mut().filter(|(_, k)| is_kept(k)) {
            t.main = false;
        }
    }
    let pieces = (0..ours.len())
        .map(|k| placed.iter().position(|(_, p)| *p == Some(k)))
        .collect();
    if !kept.is_empty() && !placed.iter().any(|(t, _)| t.main) {
        if let Some((t, _)) = placed.first_mut() {
            t.main = true;
        }
    }
    part.function_template = placed.into_iter().map(|(t, _)| t).collect();
    part.cp_pattern = pattern(pattern_now.into_values().collect());
    // A card's channels and supply name the pins of its box: with a pin kept they stay as held.
    if kept.iter().any(|k| ours[*k].is_box()) {
        part.sections.plc = held.sections.plc.clone();
    }
    let pins = (pins.into_iter())
        .map(|(i, at)| (i, if back.contains(&i) { i } else { at }))
        .chain(back.iter().map(|i| (*i, *i)))
        .collect();
    Laid {
        taken: vec![true; new.function_template.len()],
        part,
        pieces,
        pins,
        ports: BTreeMap::new(),
        lines,
    }
}

/// The pin of `new` each pin of its older version `old` is (rule 10): the one of its index and name, else the one of
/// its name, else the one of its index (a pin renamed).
fn same_pins(old: &Part, new: &Part) -> BTreeMap<u16, u16> {
    let end = |c: &CpData| End {
        idx: c.idx,
        pin: Some(c.idx),
        def: None,
        name: c.designation.to_string(),
    };
    let (a, b): (Vec<End>, Vec<End>) = (
        old.cp_pattern.iter().map(end).collect(),
        new.cp_pattern.iter().map(end).collect(),
    );
    let to = follow_ends(&a, &b, false);
    (a.iter().zip(to))
        .filter_map(|(x, to)| Some((x.idx, b[to?].idx)))
        .collect()
}
