// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-POT-027 (a line cut by a device that is not fitted).

use super::*;
use crate::rules::mfg::meeting_junction;
use crate::rules::system::{SHOWN_DEVICES, counted, named};

/// EW-POT-027 "Line cut by a device not fitted" (doc 13 §3.3): conflict, o r, warning, potential.
pub const LINE_CUT: RuleMeta = RuleMeta {
    id: "EW-POT-027",
    message: key!("rule-ew-pot-027"),
    code: "005027",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
};

/// EW-POT-027: a connection point of a device that is not fitted, at which two wires or more come from fitted points,
/// over other points that are not fitted too. Those wires are not laid ([`ew_derive::not_laid`]), so what they joined
/// is cut apart, unless laid wires, bridges and terminals join it besides. One finding per such point, targets the
/// device and those cut apart; where two of the wires meet at a junction its fix opens Junction sequence.
#[derive(Clone, Copy, Debug)]
pub struct LineCut;

/// Each point's neighbours over some conductors.
type Joins = BTreeMap<CpRef, Vec<CpRef>>;

fn join(joins: &mut Joins, a: CpRef, b: CpRef) {
    joins.entry(a).or_default().push(b);
    joins.entry(b).or_default().push(a);
}

/// The points where the walk from `from` over `joins` stops: it goes on from those that `on` allows.
fn walk(joins: &Joins, from: CpRef, seen: &mut BTreeSet<CpRef>, on: impl Fn(CpRef) -> bool) -> Vec<CpRef> {
    let mut stops = Vec::new();
    let mut next = vec![from];
    while let Some(cp) = next.pop() {
        if !seen.insert(cp) {
            continue;
        }
        if on(cp) {
            next.extend(joins.get(&cp).into_iter().flatten().copied());
        } else {
            stops.push(cp);
        }
    }
    stops
}

impl Rule for LineCut {
    fn meta(&self) -> &'static RuleMeta {
        &LINE_CUT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let partition = q.get::<PotentialPartition>(());
        let Some(potential) = partition.get(p) else {
            return Vec::new();
        };
        let device_of = |cp: CpRef| q.functions().get(cp.function).and_then(|f| f.device);
        let gone = |cp: CpRef| device_of(cp).is_some_and(|d| !ew_derive::is_fitted(q, d));
        if !potential.cps.iter().any(|cp| gone(*cp)) {
            return Vec::new();
        }
        // The wires as drawn; a core of a cable that is not fitted brings nothing to a point.
        let derived = q.get::<PhysicalWiresOf>(p);
        let wires: Vec<&PhysicalWire> = (derived.wires.iter())
            .filter(|w| {
                let core = w.core.and_then(|c| q.conductors().get(c));
                core.is_none_or(|c| ew_derive::is_fitted(q, c.cable))
            })
            .collect();
        // What each point is wired to, the wires that end on it first: a line is named from where it comes.
        let mut drawn = Joins::new();
        for (from, to) in [(0, 1), (1, 0)] {
            for w in &wires {
                drawn.entry(w.ends[to].cp).or_default().push(w.ends[from].cp);
            }
        }
        // What stays joined: the laid wires, the bridges and the two sides of a terminal.
        let mut still = Joins::new();
        for w in wires.iter().filter(|w| ew_derive::not_laid(q, w).is_none()) {
            join(&mut still, w.ends[0].cp, w.ends[1].cp);
        }
        let mut sides: BTreeMap<Id<Function>, CpRef> = BTreeMap::new();
        for &cp in potential.cps.iter().filter(|cp| !gone(**cp)) {
            let device = device_of(cp).and_then(|d| q.devices().get(d));
            if device.is_some_and(|d| d.aspects.terminal.is_some()) {
                join(&mut still, *sides.entry(cp.function).or_insert(cp), cp);
            }
            for (a, b) in bridges_at(q, cp)
                .into_iter()
                .filter(|(a, b)| !gone(*a) && !gone(*b))
            {
                join(&mut still, a, b);
            }
        }
        let mut out = Vec::new();
        for &at in potential.cps.iter().filter(|cp| gone(**cp)) {
            let Some(device) = device_of(at) else {
                continue;
            };
            // The fitted points behind each wire at this one, and one of them for each part of the line they are on.
            let behind: Vec<Vec<CpRef>> = (drawn.get(&at).into_iter().flatten())
                .map(|to| walk(&drawn, *to, &mut BTreeSet::from([at]), gone))
                .filter(|ends| !ends.is_empty())
                .collect();
            if behind.len() < 2 {
                continue;
            }
            let mut joined = BTreeSet::new();
            let mut apart = Vec::new();
            for end in behind.into_iter().flatten() {
                if !joined.contains(&end) {
                    walk(&still, end, &mut joined, |_| true);
                    apart.push(end);
                }
            }
            let [first, others @ ..] = apart.as_slice() else {
                continue;
            };
            if others.is_empty() {
                continue;
            }
            let tag = full_tag(q, device, ew_derive::text::record(Kind::Device));
            let more = others.len().saturating_sub(SHOWN_DEVICES);
            let shown = others.iter().take(SHOWN_DEVICES).map(|cp| cp_label(q, *cp));
            let junction = meeting_junction(q, wires.iter().copied(), at);
            let cut: BTreeSet<Id<Device>> = apart.iter().filter_map(|cp| device_of(*cp)).collect();
            let finding = Finding::new(
                &LINE_CUT,
                std::iter::once(device)
                    .chain(cut)
                    .map(|d| Target::new(Kind::Device, d)),
                format!("{}:{}", at.function, at.idx),
                tag.clone(),
            )
            .arg("device", tag)
            .arg("pin", cp_label(q, at))
            .arg("first", cp_label(q, *first))
            .arg("others", named(shown, more))
            .arg("more", counted(more))
            .arg("form", if junction.is_some() { "junction" } else { "wires" });
            out.push(match junction {
                Some(junction) => finding.with_fix(QuickFix {
                    label: text!("fix-junction-sequence"),
                    command: "junction.open".to_owned(),
                    params: serde_json::json!({ "junction": junction.to_string() }),
                }),
                None => finding,
            });
        }
        out
    }
}
