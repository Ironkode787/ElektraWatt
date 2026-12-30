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
//!   others then hold 0 mm; a number of one's own on each of them, so that a line that goes leaves it);
//! - a line that goes leaves the tube's values to the lines that stay; its length only where the tube still runs between
//!   its two ends (a tube drawn whole again): a half left of it is not as long. A half pasted back brings the length,
//!   which a copy of it carries, once;
//! - tubes joined into one, or drawn on: the length is the sum where each had a typed one, else none; the tube and the
//!   line kind set on the line the lists name it by, else the other's (a working line sets none);
//! - a tube made into several, by a tee or a device in it, by its pair being none any more (a second target) or by the
//!   line in its middle going: each part keeps its tube, none its typed length (nobody measured the parts), a fitting
//!   stays at its own end, and a number of one's own on one of them, that of the line the tube was listed by.
//!
//! What a tube before held and no tube holds after is said in a notice, whatever the command did. A tube new in the
//! transaction keeps what the command set. A second run finds every value in place and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{CpRef, FluidTube, FluidTubes, IpPairingQ, Q, TubeRows, typed_sum};
use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::Ident;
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

/// The number of one's own that line `c` holds; `None` for a counter or none.
fn own_number(c: &Connection) -> Option<&Ident> {
    match &c.number {
        NumberSpec::Frozen(tag) => Some(tag),
        _ => None,
    }
}

/// Whether the transaction changed what a tube is made of: a fluid line made, removed or given other ends, values or
/// a number of one's own, or an interruption point made, removed or changed.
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
            (Some(b), Some(a)) => {
                (&b.a, &b.b, &b.kind, own_number(&b)) != (&a.a, &a.b, &a.kind, own_number(&a))
            }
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
                        if (&c.a, &c.b, x, own_number(c)) == (&d.a, &d.b, y, own_number(d)))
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

    /// Whether a line of tube `t` before is gone.
    fn lost_a_line(&self, t: usize) -> bool {
        let mut lines = self.before[t].constituents.iter();
        lines.any(|l| fluid(self.qa, *l).is_none())
    }

    /// The numbers of one's own that the lines of tube `t` before held, its own line's first.
    fn own_numbers(&self, t: usize) -> Vec<Ident> {
        let was = &self.before[t];
        let own_first = std::iter::once(&was.id).chain(&was.constituents);
        let mut out: Vec<Ident> = Vec::new();
        for tag in own_first.filter_map(|l| own_number(fluid(self.qb, *l)?.0)) {
            if !out.contains(tag) {
                out.push(tag.clone());
            }
        }
        out
    }

    /// Whether tube `a` now has the number of tube `t` before: of the tubes that one is in, the one that has its own
    /// line, else the first.
    fn has_its_number(&self, a: usize, t: usize) -> bool {
        let Some(into) = self.into.get(&t) else {
            return false;
        };
        let own = |n: &&usize| self.after[**n].constituents.contains(&self.before[t].id);
        into.iter().find(own).or_else(|| into.first()) == Some(&a)
    }

    /// The name of tube `t` before, as the lists named it.
    fn name(&self, t: usize) -> TextArg {
        name(self.qb, self.before[t].id)
    }
}

/// The name of the tube whose own line is `own`, as the lists of the state `q` name it.
fn name(q: &Q, own: Line) -> TextArg {
    let rows = q.get::<TubeRows>(());
    let row = rows.iter().find(|r| r.id == own);
    row.map_or_else(
        || String::new().into(),
        |r| r.name_arg(q, &ew_derive::short_names(q)),
    )
}

/// What the lines of one tube hold: its length on one of them, its tube and its line kind on all.
#[derive(Default)]
struct Wanted {
    /// `None`: as it stands. A typed length stands on the own line, 0 mm on the others.
    length: Option<LengthSource>,
    tube: Option<TubeSpec>,
    kind: Option<LineKind>,
}

/// The value the command changed on a line of `a`, the tube's own line first: `read` of the lines whose value differs.
fn changed<T: PartialEq>(t: &Tubes<'_>, a: &FluidTube, read: impl Fn(&FluidLine) -> T) -> Vec<T> {
    changed_on(t, a, |_, line| read(line))
}

/// [`changed`], of the connection too.
fn changed_on<T: PartialEq>(
    t: &Tubes<'_>,
    a: &FluidTube,
    read: impl Fn(&Connection, &FluidLine) -> T,
) -> Vec<T> {
    let value = |q: &Q, l: Line| fluid(q, l).map(|(c, line)| read(c, line));
    std::iter::once(&a.id)
        .chain(a.constituents.iter().filter(|l| **l != a.id))
        .filter_map(|l| {
            let (was, is) = (value(t.qb, *l)?, value(t.qa, *l)?);
            (was != is).then_some(is)
        })
        .collect()
}

/// What becomes of the typed length of a tube.
enum Length {
    /// Its lines stand as they are.
    Stands,
    /// This one, on its own line; its other lines hold 0 mm.
    Is(Nm),
    /// None.
    Off,
    /// None: it is the half left of a tube whose other half went. Its lines hold 0 mm, by which the half pasted back,
    /// the length on it, is known.
    Left,
}

/// The length typed for the tube of the lines `lines`; `None` where it has none (a sum of 0 mm: none of its own).
fn whole(q: &Q, lines: &[Line]) -> Option<Nm> {
    typed_sum(q, lines).filter(|n| n.0 > 0)
}

/// What the lines `lines` hold as typed lengths, whether or not each of them has one.
fn held(q: &Q, lines: &[Line]) -> Nm {
    let each = lines.iter().filter_map(|l| typed_sum(q, &[*l]));
    Nm(each.fold(0i64, |sum, n| sum.saturating_add(n.0)))
}

/// The lines of tube `a` that are new in the transaction.
fn new_lines(t: &Tubes<'_>, a: &FluidTube) -> Vec<Line> {
    let lines = a.constituents.iter().copied();
    lines.filter(|l| fluid(t.qb, *l).is_none()).collect()
}

/// The length tube `a`, made of the tubes `from`, has now: the one typed on it, else what its tubes before had; and
/// whether their lengths went on with it or were typed over (`false`: what they held is lost).
fn length(t: &Tubes<'_>, a: &FluidTube, from: &[usize]) -> (Length, bool) {
    let new = new_lines(t, a);
    let left = new.is_empty() && from.iter().any(|b| t.lost_a_line(*b));
    let off = if left { Length::Left } else { Length::Off };
    if from.iter().any(|b| t.several(*b)) {
        return (off, false);
    }
    if let [one] = from {
        let typed = changed(t, a, |l| l.length.clone());
        // Not what this normaliser itself took off a line in a pass before.
        if new.is_empty() && !left && !typed.is_empty() {
            let typed = typed.iter().find_map(|l| match l {
                LengthSource::Manual(n) if n.0 > 0 => Some(*n),
                _ => None,
            });
            return (typed.map_or(Length::Off, Length::Is), true);
        }
        let was = &t.before[*one];
        let (mut before, mut now) = (was.ends, a.ends);
        before.sort();
        now.sort();
        if before == now {
            return (
                whole(t.qb, &was.constituents).map_or(Length::Stands, Length::Is),
                true,
            );
        }
        if left {
            return (off, false);
        }
    }
    let brought = (!new.is_empty()).then(|| whole(t.qa, &new));
    let each = from.iter().map(|b| {
        let lines = &t.before[*b].constituents;
        // A half that was left has 0 mm on its lines: the half that comes back brings the length of the whole.
        let left = matches!(brought, Some(Some(_))) && typed_sum(t.qb, lines) == Some(Nm(0));
        whole(t.qb, lines).or(left.then_some(Nm(0)))
    });
    each.chain(brought)
        .try_fold(Nm(0), |sum, n| sum.0.checked_add(n?.0).map(Nm))
        .map_or((Length::Off, false), |n| (Length::Is(n), true))
}

/// Whether tube `a`, all of whose lines are new, stands at an interruption point that joins no two lines (a source with
/// several targets): a copy of a part of a tube, on which a length copied is not its own.
fn copied_part(t: &Tubes<'_>, a: &FluidTube) -> bool {
    let pairing = t.qa.get::<IpPairingQ>(());
    a.constituents.iter().all(|l| fluid(t.qb, *l).is_none())
        && a.ends
            .into_iter()
            .filter_map(CpRef::of)
            .filter_map(|cp| pairing.at(cp))
            .any(|ip| !pairing.partners(ip).is_empty() && pairing.pair_of(ip).is_none())
}

/// The fluid lines `lines` of the state `q`, without a typed length.
fn unmeasured(q: &Q, lines: &[Line]) -> Vec<Connection> {
    let lines = lines.iter().filter_map(|l| fluid(q, *l));
    lines
        .map(|(c, line)| {
            let (mut row, mut next) = (c.clone(), line.clone());
            next.length = LengthSource::Missing;
            row.kind = ConnectionKind::Fluid(Box::new(next));
            row
        })
        .collect()
}

/// The value `read` of tube `a`, made of the tubes `from`, and the others its lines had, which it cannot keep: the one
/// changed on it, else the first that a person set (`set`), the line the lists name the tube by first.
fn one_value<T: PartialEq>(
    t: &Tubes<'_>,
    a: &FluidTube,
    from: &[usize],
    read: impl Fn(&FluidLine) -> T,
    set: impl Fn(&T) -> bool,
) -> (Option<T>, Vec<T>) {
    if let [one] = from
        && !t.several(*one)
        && let Some(value) = changed(t, a, &read).into_iter().next()
    {
        return (Some(value), Vec::new());
    }
    let on = |q: &Q, l: Line| fluid(q, l).map(|(_, line)| read(line)).filter(&set);
    let of_before = from.iter().map(|b| &t.before[*b]).filter_map(|b| {
        let own_first = std::iter::once(&b.id).chain(&b.constituents);
        own_first.copied().find_map(|l| on(t.qb, l))
    });
    let of_new = new_lines(t, a).into_iter().filter_map(|l| on(t.qa, l));
    // A new line's own comes first where that is the own line.
    let own_is_new = fluid(t.qb, a.id).is_none();
    let own = own_is_new.then(|| on(t.qa, a.id)).flatten();
    let mut held: Vec<T> = Vec::new();
    for value in own.into_iter().chain(of_before).chain(of_new) {
        if !held.contains(&value) {
            held.push(value);
        }
    }
    let mut held = held.into_iter();
    (held.next(), held.collect())
}

/// The number of one's own of tube `n` now, `a`, made of the tubes `from`, and the others its lines had, which go: the
/// one typed or emptied on it, else the first of those its tubes before leave to it.
fn number(t: &Tubes<'_>, n: usize, a: &FluidTube, from: &[usize]) -> (Option<Ident>, Vec<Ident>) {
    let new = new_lines(t, a);
    if let [one] = from
        && new.is_empty()
        && !t.several(*one)
        && let Some(set) = changed_on(t, a, |c, _| own_number(c).cloned()).into_iter().next()
    {
        return (set, Vec::new());
    }
    let on = |lines: Vec<Line>| {
        lines
            .into_iter()
            .filter_map(|l| own_number(fluid(t.qa, l)?.0).cloned())
    };
    let own_is_new: Vec<Line> = new.iter().copied().filter(|l| *l == a.id).collect();
    let of_before = from
        .iter()
        .filter(|b| t.has_its_number(n, **b))
        .flat_map(|b| t.own_numbers(*b));
    // What was put on a line of it in this transaction, a released number given back (`tube_tags`) included.
    let set_now = changed_on(t, a, |c, _| own_number(c).cloned())
        .into_iter()
        .flatten();
    let mut held: Vec<Ident> = Vec::new();
    for tag in on(own_is_new).chain(of_before).chain(on(new)).chain(set_now) {
        if !held.contains(&tag) {
            held.push(tag);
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
    // The tubes before whose typed length no tube after holds: said once each, below.
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    let length_off = |name: TextArg, n: Nm| {
        let metres = ew_derive::layout::metres_of_nm(n.0.into()).to_string();
        text!("notice-lost-tube-length", name, metres)
    };
    for (n, from) in &t.made_of {
        let a = &t.after[*n];
        let mut want = Wanted::default();
        let (typed, goes_on) = length(&t, a, from);
        if goes_on {
            kept.extend(from);
        } else if !from.iter().any(|b| t.several(*b)) {
            // A line drawn on or pasted with a length of its own.
            let n = held(qa, &new_lines(&t, a));
            if n.0 > 0 {
                notices.push(length_off(name(qa, a.id), n));
            }
        }
        want.length = match typed {
            Length::Stands => None,
            Length::Is(n) => (typed_sum(qa, &a.constituents) != Some(n)).then_some(LengthSource::Manual(n)),
            Length::Off => Some(LengthSource::Missing),
            Length::Left => (held(qa, &a.constituents).0 > 0).then_some(LengthSource::Manual(Nm(0))),
        };
        let (tube, lost) = one_value(&t, a, from, |l| l.tube.clone(), |tube| !tube.is_empty());
        if let Some(tube) = &tube {
            for l in &lost {
                notices.push(text!(
                    "notice-lost-tube-size",
                    t.name(from[0]),
                    ew_derive::tube_spec_text(qa, tube),
                    ew_derive::tube_spec_text(qa, l)
                ));
            }
        }
        want.tube = tube;
        // A working line is what a tube is without a kind of its own.
        let (kind, lost) = one_value(&t, a, from, |l| l.line_kind.clone(), |k| *k != LineKind::Working);
        if let Some(kind) = &kind {
            for l in &lost {
                let [is, goes] = [kind, l].map(ew_derive::text::line_kind);
                notices.push(text!("notice-lost-tube-kind", t.name(from[0]), is, goes));
            }
        }
        want.kind = kind;
        let (own, others) = number(&t, *n, a, from);
        if let Some(own) = &own {
            for tag in others {
                notices.push(text!("notice-lost-tube-number", own.to_string(), tag.to_string()));
            }
        }
        for l in &a.constituents {
            let Some((c, line)) = fluid(qa, *l) else { continue };
            let mut next = line.clone();
            if let Some(length) = &want.length {
                next.length = match length {
                    LengthSource::Manual(_) if *l != a.id => LengthSource::Manual(Nm(0)),
                    length => length.clone(),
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
                    None if from.iter().any(|b| t.several(*b)) => None,
                    None => continue,
                };
                if side == 0 {
                    next.fitting_a = fitting;
                } else {
                    next.fitting_b = fitting;
                }
            }
            if next != *line || own_number(c) != own.as_ref() {
                let mut row = c.clone();
                row.kind = ConnectionKind::Fluid(Box::new(next));
                if own_number(c) != own.as_ref() {
                    row.number = own.clone().map_or(NumberSpec::Unassigned, NumberSpec::Frozen);
                }
                rows.push(row);
            }
        }
    }
    for b in t.into.keys().filter(|b| !kept.contains(b)) {
        let n = held(qb, &t.before[*b].constituents);
        if n.0 > 0 {
            notices.push(length_off(t.name(*b), n));
        }
    }
    let of_none = |(n, _): &(usize, &FluidTube)| !t.made_of.contains_key(n);
    for (_, a) in t.after.iter().enumerate().filter(of_none) {
        let n = held(qa, &a.constituents);
        if n.0 > 0 && copied_part(&t, a) {
            notices.push(length_off(name(qa, a.id), n));
            rows.extend(unmeasured(qa, &a.constituents));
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
