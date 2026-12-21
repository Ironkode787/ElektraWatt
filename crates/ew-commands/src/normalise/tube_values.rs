// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-7 `tube_values` (doc 11 §4.2, §2.4 rule 9): a tube's own values follow the tube.
//!
//! A tube is derived ([`ew_derive::FluidTubes`]): a fluid line, or the lines joined through pairs of interruption
//! points. What a person set for it (its length, its tube part and sizes, its line kind, a number of his own, the
//! fittings at its ends) is stored on its lines. Whatever the command was, this one normaliser puts each value back
//! with its tube, from the tubes before the command and those after it:
//!
//! - a value changed on one line of a tube is the tube's: its other lines take it (the length stands on one line, the
//!   others then hold 0 mm);
//! - a line that goes leaves the tube's values to the lines that stay; its length only where the tube still runs between
//!   its two ends (a tube drawn whole again): deleted with an end, the line takes the length typed on it along, so that
//!   a half cut and pasted elsewhere brings it back, once;
//! - tubes joined into one, or drawn on: the length is the sum where each had a typed one, else none; the tube set on
//!   the line the lists name it by, else the other's;
//! - a tube cut in two by a tee or a device in it: both parts keep its tube, neither its typed length (nobody measured
//!   the parts), and a fitting stays at its own end;
//! - a tube parted because its pair is none any more (a second target): its lines keep what stands on them, so that the
//!   tube is whole again with the pair.
//!
//! What a tube cannot keep is said in a notice. A tube new in the transaction keeps what the command set. A second run
//! finds every value in place and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{FluidTube, FluidTubes, Q, TubeRows, own_tube_spec, typed_sum};
use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_model::{AnyRow, EndpointKey};
use ew_schema::{
    Connection, ConnectionKind, FluidLine, FunctionKind, Kind, LengthSource, LineKind, NumberSpec, PartRef,
    TubeSpec,
};
use ew_units::Nm;

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser N-FL-7.
#[derive(Clone, Copy, Debug, Default)]
pub struct TubeValues;

/// A line of a tube.
type Line = Id<Connection>;

/// Fluid line `id` of the state `q`, with its connection.
fn fluid(q: &Q, id: Line) -> Option<(&Connection, &FluidLine)> {
    let c = q.connections().get(id)?;
    match &c.kind {
        ConnectionKind::Fluid(line) => Some((c, line)),
        _ => None,
    }
}

/// The two ends of a connection, a then b.
fn ends(c: &Connection) -> [Option<EndpointKey>; 2] {
    [EndpointKey::of(&c.a), EndpointKey::of(&c.b)]
}

/// The fitting of line `id` at its end `at` in the state `q`; `None`: the line does not end there.
fn fitting_at(q: &Q, id: Line, at: EndpointKey) -> Option<Option<PartRef>> {
    let (c, line) = fluid(q, id)?;
    let side = ends(c).iter().position(|e| *e == Some(at))?;
    Some([&line.fitting_a, &line.fitting_b][side].clone())
}

/// Whether the transaction changed what a tube is made of: a fluid line made, removed or given other ends or values,
/// or an interruption point made, removed or changed.
fn touched(tx: &TxBuilder<'_>) -> bool {
    let line = |r: Option<AnyRow>| match r {
        Some(AnyRow::Connection(c)) if matches!(c.kind, ConnectionKind::Fluid(_)) => Some(c),
        _ => None,
    };
    let point = |r: Option<AnyRow>| match r {
        Some(AnyRow::Function(f)) => match &f.kind {
            FunctionKind::Ip(spec) => Some(spec.clone()),
            _ => None,
        },
        _ => None,
    };
    tx.changed_of(Kind::Connection)
        .iter()
        .any(|k| match (line(tx.base_row(k)), line(tx.row(k))) {
            (Some(b), Some(a)) => (&b.a, &b.b, &b.kind) != (&a.a, &a.b, &a.kind),
            (None, None) => false,
            _ => true,
        })
        || tx
            .changed_of(Kind::Function)
            .iter()
            .any(|k| point(tx.base_row(k)) != point(tx.row(k)))
}

/// The tubes before and after the command, and how the ones came from the others.
struct Tubes<'q> {
    qb: &'q Q,
    qa: &'q Q,
    before: std::sync::Arc<Vec<FluidTube>>,
    after: std::sync::Arc<Vec<FluidTube>>,
    /// The tubes after that the command changed, each with the tubes before it is made of, that of its own line first.
    made_of: BTreeMap<usize, Vec<usize>>,
    /// The tubes after that each tube before went into.
    into: BTreeMap<usize, BTreeSet<usize>>,
}

impl<'q> Tubes<'q> {
    fn new(qb: &'q Q, qa: &'q Q) -> Tubes<'q> {
        let (before, after) = (qb.get::<FluidTubes>(()), qa.get::<FluidTubes>(()));
        let mut of_line: BTreeMap<Line, usize> = BTreeMap::new();
        let mut at_end: BTreeMap<EndpointKey, Vec<usize>> = BTreeMap::new();
        for (i, t) in before.iter().enumerate() {
            of_line.extend(t.constituents.iter().map(|l| (*l, i)));
            for e in t.ends {
                at_end.entry(e).or_default().push(i);
            }
        }
        let holds = |q: &Q, l: Line, e: EndpointKey| fitting_at(q, l, e).is_some();
        let mut made_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (n, a) in after.iter().enumerate() {
            let same = of_line.get(&a.id).is_some_and(|i| before[*i] == *a)
                && a.constituents.iter().all(|l| {
                    matches!((fluid(qb, *l), fluid(qa, *l)), (Some((c, x)), Some((d, y)))
                        if (&c.a, &c.b, x) == (&d.a, &d.b, y))
                });
            if same {
                continue;
            }
            let mut from: Vec<usize> = Vec::new();
            let own_first = std::iter::once(&a.id).chain(&a.constituents);
            for t in own_first.filter_map(|l| of_line.get(l)) {
                if !from.contains(t) {
                    from.push(*t);
                }
            }
            // A tube before that ended where this one does, its line there gone from that end: this tube's line there
            // is new (a cut) or took over a tube of which no line is left (a join).
            for e in a.ends {
                let Some(l) = a.constituents.iter().find(|l| holds(qa, **l, e)) else {
                    continue;
                };
                if holds(qb, *l, e) {
                    continue;
                }
                for t in at_end.get(&e).into_iter().flatten() {
                    let was = &before[*t];
                    let left = was
                        .constituents
                        .iter()
                        .any(|x| holds(qb, *x, e) && !holds(qa, *x, e));
                    let gone = was.constituents.iter().all(|x| fluid(qa, *x).is_none());
                    if left && (gone || fluid(qb, *l).is_none()) && !from.contains(t) {
                        from.push(*t);
                    }
                }
            }
            if !from.is_empty() {
                made_of.insert(n, from);
            }
        }
        let mut into: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (a, from) in &made_of {
            for t in from {
                into.entry(*t).or_default().insert(*a);
            }
        }
        Tubes {
            qb,
            qa,
            before,
            after,
            made_of,
            into,
        }
    }

    /// Whether tube `t` before is in several tubes now.
    fn several(&self, t: usize) -> bool {
        self.into.get(&t).is_some_and(|a| a.len() > 1)
    }

    /// Whether every line of tube `t` before still runs between its two ends.
    fn lines_stand(&self, t: usize) -> bool {
        self.before[t].constituents.iter().all(|l| {
            let at = |q| fluid(q, *l).map(|(c, _)| ends(c));
            at(self.qb) == at(self.qa)
        })
    }

    /// Whether a line of tube `t` before is gone.
    fn lost_a_line(&self, t: usize) -> bool {
        let mut lines = self.before[t].constituents.iter();
        lines.any(|l| fluid(self.qa, *l).is_none())
    }

    /// Whether tube `t` before was cut in two.
    fn cut(&self, t: usize) -> bool {
        self.several(t) && !self.lines_stand(t)
    }

    /// The lines of tube `t` before whose values count in tube `a` now: all, but only `a`'s own where the tube was
    /// parted with its lines standing.
    fn lines_in(&self, t: usize, a: &FluidTube) -> Vec<Line> {
        let parted = self.several(t);
        self.before[t]
            .constituents
            .iter()
            .copied()
            .filter(|l| !parted || self.cut(t) || a.constituents.contains(l))
            .collect()
    }

    /// The name of tube `t` before, as the lists named it.
    fn name(&self, t: usize) -> TextArg {
        self.qb
            .get::<TubeRows>(())
            .iter()
            .find(|r| r.id == self.before[t].id)
            .map(|r| r.name_arg())
            .unwrap_or_else(|| String::new().into())
    }
}

/// What the lines of one tube hold: its length on one of them, its tube and, where it was changed, its kind on all.
#[derive(Default)]
struct Wanted {
    /// `Some(None)`: no typed length; `None`: as it stands.
    length: Option<Option<Nm>>,
    tube: Option<TubeSpec>,
    kind: Option<LineKind>,
}

/// The value the command changed on a line of `a`, the tube's own line first: `read` of the lines whose value differs.
fn changed<T: PartialEq>(t: &Tubes<'_>, a: &FluidTube, read: impl Fn(&FluidLine) -> T) -> Vec<T> {
    std::iter::once(&a.id)
        .chain(a.constituents.iter().filter(|l| **l != a.id))
        .filter_map(|l| {
            let (was, is) = (read(fluid(t.qb, *l)?.1), read(fluid(t.qa, *l)?.1));
            (was != is).then_some(is)
        })
        .collect()
}

/// The length tube `a`, made of the tubes `from`, has now (`Some(None)`: none typed): the one typed on it, else what
/// its tubes before had; `None` where its lines stand as they are.
fn length(t: &Tubes<'_>, a: &FluidTube, from: &[usize]) -> Option<Option<Nm>> {
    if from.iter().any(|b| t.cut(*b)) {
        return Some(None);
    }
    let new: Vec<Line> = a
        .constituents
        .iter()
        .copied()
        .filter(|l| fluid(t.qb, *l).is_none())
        .collect();
    if let [one] = from
        && !t.several(*one)
    {
        let typed = changed(t, a, |l| l.length.clone());
        if !typed.is_empty() {
            return Some(typed.iter().find_map(|l| match l {
                LengthSource::Manual(n) if n.0 > 0 => Some(*n),
                _ => None,
            }));
        }
        let (mut was, mut is) = (t.before[*one].ends, a.ends);
        was.sort();
        is.sort();
        if was == is {
            return typed_sum(t.qb, &t.before[*one].constituents).map(Some);
        }
        if new.is_empty() && t.lost_a_line(*one) {
            return None;
        }
    }
    Some(
        from.iter()
            .map(|b| typed_sum(t.qb, &t.lines_in(*b, a)))
            .chain([typed_sum(t.qa, &new)])
            .try_fold(Nm(0), |sum, n| sum.0.checked_add(n?.0).map(Nm)),
    )
}

/// The tube set on tube `a`, made of the tubes `from`, and the others its lines had, which it cannot keep.
fn tube(t: &Tubes<'_>, a: &FluidTube, from: &[usize]) -> (Option<TubeSpec>, Vec<TubeSpec>) {
    if let [one] = from
        && !t.several(*one)
        && let Some(set) = changed(t, a, |l| l.tube.clone()).into_iter().next()
    {
        return (Some(set), Vec::new());
    }
    let of_before = from
        .iter()
        .map(|b| own_tube_spec(t.qb, t.before[*b].id, &t.lines_in(*b, a)));
    let of_new = a
        .constituents
        .iter()
        .filter(|l| fluid(t.qb, **l).is_none())
        .map(|l| own_tube_spec(t.qa, *l, &[]));
    let mut held: Vec<TubeSpec> = Vec::new();
    // The tube the lists name this one by comes first: a new line's own where that is the own line.
    let own_is_new = fluid(t.qb, a.id).is_none();
    let own = own_is_new.then(|| own_tube_spec(t.qa, a.id, &[]));
    for spec in own.into_iter().chain(of_before).chain(of_new) {
        if !spec.is_empty() && !held.contains(&spec) {
            held.push(spec);
        }
    }
    let mut held = held.into_iter();
    (held.next(), held.collect())
}

/// The rows of the changed tubes' lines as they should stand, those that differ, and what the tubes could not keep.
fn settle(qb: &Q, qa: &Q) -> (Vec<Connection>, Vec<Text>) {
    let t = Tubes::new(qb, qa);
    let mut rows: Vec<Connection> = Vec::new();
    let mut notices: Vec<Text> = Vec::new();
    let mut unmeasured: BTreeSet<usize> = BTreeSet::new();
    for (n, from) in &t.made_of {
        let a = &t.after[*n];
        let mut want = Wanted {
            kind: changed(&t, a, |l| l.line_kind.clone()).into_iter().next(),
            ..Wanted::default()
        };
        let typed: Vec<Nm> = a
            .constituents
            .iter()
            .filter_map(|l| match fluid(qa, *l)?.1.length {
                LengthSource::Manual(n) => Some(n),
                _ => None,
            })
            .collect();
        match length(&t, a, from) {
            Some(Some(n)) if n.0 > 0 && typed_sum(qa, &a.constituents) != Some(n) => {
                want.length = Some(Some(n));
            }
            Some(None) if !typed.is_empty() => {
                want.length = Some(None);
                let edited = matches!(from.as_slice(), [one] if !t.several(*one))
                    && !changed(&t, a, |l| l.length.clone()).is_empty();
                if !edited && typed.iter().any(|n| n.0 > 0) {
                    unmeasured.extend(from);
                }
            }
            // The length stood on a line that went with its end.
            None if typed.iter().all(|n| n.0 == 0) => {
                unmeasured.extend(from.iter().filter(|b| t.lost_a_line(**b)));
            }
            _ => {}
        }
        let (tube, lost) = tube(&t, a, from);
        if let Some(tube) = &tube {
            for l in &lost {
                notices.push(text!(
                    "notice-tube-size-off",
                    t.name(from[0]),
                    ew_derive::tube_spec_text(qa, tube),
                    ew_derive::tube_spec_text(qa, l)
                ));
            }
        }
        want.tube = tube;
        // A number of one's own on the line a tube was listed by goes on with the tube: with whether that line is gone.
        let own_number = from
            .iter()
            .filter(|b| !t.several(**b))
            .map(|b| t.before[*b].id)
            .filter(|l| *l != a.id)
            .filter_map(|l| match &fluid(qb, l)?.0.number {
                NumberSpec::Frozen(tag) => Some((tag.clone(), fluid(qa, l).is_none())),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut number = None;
        if let Some((own, _)) = fluid(qa, a.id) {
            let mut kept = match &own.number {
                NumberSpec::Frozen(tag) => Some(tag.clone()),
                _ => None,
            };
            for (tag, gone) in own_number {
                match &kept {
                    None => {
                        kept = Some(tag.clone());
                        number = Some(NumberSpec::Frozen(tag));
                    }
                    Some(k) if gone && *k != tag => {
                        notices.push(text!("notice-tube-number-off", k.to_string(), tag.to_string()))
                    }
                    Some(_) => {}
                }
            }
        }
        for l in &a.constituents {
            let Some((c, line)) = fluid(qa, *l) else { continue };
            let mut next = line.clone();
            if let Some(length) = &want.length {
                next.length = match length {
                    Some(n) if *l == a.id => LengthSource::Manual(*n),
                    Some(_) => LengthSource::Manual(Nm(0)),
                    None => LengthSource::Missing,
                };
            }
            if let Some(tube) = &want.tube {
                next.tube.clone_from(tube);
            }
            if let Some(kind) = &want.kind {
                next.line_kind.clone_from(kind);
            }
            let was = fluid(qb, *l).map(|(c, _)| ends(c));
            for (side, end) in ends(c).into_iter().enumerate() {
                let Some(end) = end.filter(|e| was.is_none_or(|w| w[side] != Some(*e))) else {
                    continue;
                };
                // The line that ended here before gave the end up: its fitting stays at the end.
                let handed = from
                    .iter()
                    .flat_map(|b| &t.before[*b].constituents)
                    .filter(|x| fitting_at(qa, **x, end).is_none() || *x == l)
                    .find_map(|x| fitting_at(qb, *x, end));
                let fitting = match handed {
                    Some(f) => f,
                    None if from.iter().any(|b| t.cut(*b)) => None,
                    None => continue,
                };
                if side == 0 {
                    next.fitting_a = fitting;
                } else {
                    next.fitting_b = fitting;
                }
            }
            let number = number.clone().filter(|_| *l == a.id);
            if next != *line || number.is_some() {
                let mut row = c.clone();
                row.kind = ConnectionKind::Fluid(Box::new(next));
                if let Some(number) = number {
                    row.number = number;
                }
                rows.push(row);
            }
        }
    }
    for b in unmeasured {
        let typed = t.before[b]
            .constituents
            .iter()
            .filter_map(|l| typed_sum(qb, &[*l]));
        let n = typed.fold(0i64, |sum, n| sum.saturating_add(n.0));
        if n > 0 {
            notices.push(text!(
                "notice-tube-length-off",
                t.name(b),
                ew_derive::layout::metres_of_nm(n.into()).to_string()
            ));
        }
    }
    (rows, notices)
}

impl Normaliser for TubeValues {
    fn id(&self) -> &'static str {
        "tube_values"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        if !touched(tx) {
            return Ok(false);
        }
        let now = tx.planning_model()?.clone();
        let (rows, notices) = settle(&Q::new(tx.base_model()), &Q::new(&now));
        for n in notices {
            tx.notice(n);
        }
        let changed = !rows.is_empty();
        for row in rows {
            tx.put(row);
        }
        Ok(changed)
    }
}
