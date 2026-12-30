// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-5 `tube_tags` (doc 11 §4.2, FR-FLU-011): the line tags of fluid lines.
//!
//! The tag of a fluid line is its `Connection.number`. Under the project's line-tag scheme `page_counter`
//! (`ProjectSettings.fluid.line_tags`), a fluid line of the transaction that has no counter, or a counter another
//! fluid line of its page holds (a copy, a move to another page), gets the lowest counter free on its page (in ID
//! order of the lines); a line on no page gets none. A counter is held too where it would print what a tube of the
//! project shows as a tag of its own (201.5 frozen or typed). The transaction that turns the scheme on counts every fluid line
//! of the project as one of its own, so that the lines drawn already are numbered in the same undo step (doc 11 §2.4
//! rule 4). Without a scheme (none, or `none`) a new fluid line carries no counter (a copied one is reset) and the
//! counters held stay, printing nothing. A frozen tag is an explicit user value and stays.
//!
//! The last released revision keeps its tube numbers (doc 11 §2.4 rule 4, `ew_derive::release_tubes`). A tube the
//! transaction draws between the connection points of a released one, where no tube was between them on that page
//! before, gets its number back, a typed one included, unless another line holds it. A line that is new or comes to a
//! page takes no counter that revision gave another tube.

use std::collections::BTreeSet;

use ew_derive::{FluidTube, FluidTubes, Q};
use ew_ids::Id;
use ew_model::AnyRow;
use ew_schema::{AssignedNumber, Connection, ConnectionKind, FunctionKind, Kind, LineTagScheme, NumberSpec, Page};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser N-FL-5.
#[derive(Clone, Copy, Debug, Default)]
pub struct TubeTags;

impl Normaliser for TubeTags {
    fn id(&self) -> &'static str {
        "tube_tags"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let page_counter =
            |p: &ew_schema::Project| p.settings.fluid.line_tags == Some(LineTagScheme::PageCounter);
        let scheme = page_counter(&tx.project());
        let turned_on = scheme && !page_counter(Q::new(tx.base_model()).project());
        let mut changed = false;
        let mut keys: Vec<Id<Connection>> = if turned_on {
            tx.iter::<Connection>().iter().map(|c| c.id).collect()
        } else {
            tx.changed_of(Kind::Connection)
                .into_iter()
                .map(|k| k.1.cast::<Connection>())
                .collect()
        };
        // The state after the command, read only where a fluid line or an interruption point changed and a release
        // holds tube numbers.
        let ip = ip_changed(tx);
        let fluid = ip
            || keys.iter().any(|id| {
                tx.get::<Connection>(*id)
                    .is_some_and(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
            });
        let after = if fluid && release_holds_tubes(&Q::new(tx.base_model())) {
            Some(tx.planning_model()?.clone())
        } else {
            None
        };
        let after = after.as_ref().map(Q::new);
        if let Some(q) = &after {
            changed |= give_back(tx, q, &mut keys, scheme, ip)?;
        }
        keys.sort();
        keys.dedup();
        // The tags that stand on the lines themselves, read once a line needs a counter.
        let mut own_tags: Option<BTreeSet<String>> = None;
        for id in keys {
            let Some(c) = tx.get::<Connection>(id) else {
                continue;
            };
            if !matches!(c.kind, ConnectionKind::Fluid(_)) || matches!(c.number, NumberSpec::Frozen(_)) {
                continue;
            }
            let key = (Kind::Connection, id.cast());
            if !scheme {
                if tx.is_new(&key) && matches!(c.number, NumberSpec::Assigned(_)) {
                    tx.update::<Connection>(id, |c| c.number = NumberSpec::Unassigned)?;
                    changed = true;
                }
                continue;
            }
            let Some(page) = c.page else { continue };
            let held: BTreeSet<u32> = tx
                .connections_on_page(page)
                .into_iter()
                .filter(|o| *o != id)
                .filter_map(|o| tx.get::<Connection>(o))
                .filter(|o| matches!(o.kind, ConnectionKind::Fluid(_)))
                .filter_map(|o| match &o.number {
                    NumberSpec::Assigned(a) => Some(a.counter),
                    _ => None,
                })
                .collect();
            let own_tags = own_tags.get_or_insert_with(|| {
                tx.iter::<Connection>()
                    .iter()
                    .filter(|o| matches!(o.kind, ConnectionKind::Fluid(_)))
                    .filter_map(|o| match &o.number {
                        NumberSpec::Frozen(tag) => Some(tag.to_string()),
                        _ => None,
                    })
                    .collect()
            });
            let on = tx.get::<Page>(page);
            let free =
                |n: u32| !held.contains(&n) && !own_tags.contains(&ew_derive::counter_tag(on.as_deref(), n));
            // A counter the release gave another tube is not taken anew; a line that stayed keeps its own.
            let reserved = after
                .as_ref()
                .map_or_else(BTreeSet::new, |q| ew_derive::reserved_tube_counters(q, id, page));
            let stayed = matches!(tx.base_row(&key), Some(AnyRow::Connection(b)) if b.page == Some(page));
            if matches!(&c.number, NumberSpec::Assigned(a)
                if free(a.counter) && (stayed || !reserved.contains(&a.counter)))
            {
                continue;
            }
            let counter = (1..).find(|n| free(*n) && !reserved.contains(n)).unwrap_or(1);
            tx.update::<Connection>(id, |c| {
                c.number = NumberSpec::Assigned(AssignedNumber::new(counter))
            })?;
            changed = true;
        }
        Ok(changed)
    }
}

/// Whether the last released revision of `q` recorded tube numbers.
fn release_holds_tubes(q: &Q) -> bool {
    ew_derive::last_released_revision(q)
        .is_some_and(|r| r.release.as_ref().is_some_and(|r| r.tubes.is_some()))
}

/// Whether the transaction made, removed or changed an interruption point (which can join or split fluid stretches
/// without touching any connection record).
fn ip_changed(tx: &TxBuilder<'_>) -> bool {
    let ip = |r: Option<AnyRow>| match r {
        Some(AnyRow::Function(f)) => match &f.kind {
            FunctionKind::Ip(spec) => Some(spec.clone()),
            _ => None,
        },
        _ => None,
    };
    tx.changed_of(Kind::Function)
        .iter()
        .any(|k| ip(tx.base_row(k)) != ip(tx.row(k)))
}

/// Gives each tube the transaction drew again its number of the last released revision, on the lines of `q`, the state
/// after the command, and adds its own line to `keys`, for where another has taken its counter by then.
fn give_back(
    tx: &mut TxBuilder<'_>,
    q: &Q,
    keys: &mut Vec<Id<Connection>>,
    scheme: bool,
    ip: bool,
) -> Result<bool, CmdError> {
    // A tube as the workshop knows it: the connection points it ends at, and the page its number stands on.
    let known = |q: &Q, t: &FluidTube| {
        let page = q.connections().get(t.id).and_then(|c| c.page);
        (ew_derive::tube_ports(q, t), page)
    };
    let before = Q::new(tx.base_model());
    let before: Vec<_> = before
        .get::<FluidTubes>(())
        .iter()
        .map(|t| known(&before, t))
        .collect();
    let touched: BTreeSet<Id<Connection>> = keys.iter().copied().collect();
    let tubes = q.get::<FluidTubes>(());
    let mut drawn = Vec::new();
    for t in tubes.iter() {
        if !ip && !t.constituents.iter().any(|l| touched.contains(l)) {
            continue;
        }
        let now = known(q, t);
        let Some(page) = now.1 else { continue };
        // What a person typed on the tube wins.
        let typed =
            ew_derive::tube_number_line(q, t.id).is_some_and(|c| matches!(c.number, NumberSpec::Frozen(_)));
        if typed || before.contains(&now) {
            continue;
        }
        let mut numbers = ew_derive::released_tube_numbers(q, t, page);
        if !scheme {
            numbers.retain(|n| matches!(n, NumberSpec::Frozen(_)));
        }
        if !numbers.is_empty() {
            drawn.push((t, page, numbers));
        }
    }
    // The own lines of the tubes still waiting for theirs: what they hold now does not stand in the way.
    let mut waiting: BTreeSet<Id<Connection>> = drawn.iter().map(|(t, ..)| t.id).collect();
    keys.extend(&waiting);
    let mut changed = false;
    for (t, page, numbers) in drawn {
        waiting.remove(&t.id);
        let other = |l: Id<Connection>| !t.constituents.contains(&l) && !waiting.contains(&l);
        let Some(number) = numbers.into_iter().find(|n| !held(tx, page, n, scheme, other)) else {
            continue;
        };
        // A number of one's own stands on every line of its tube, a counter on the own line.
        let lines = match number {
            NumberSpec::Frozen(_) => t.constituents.clone(),
            _ => vec![t.id],
        };
        for l in lines {
            if tx.get::<Connection>(l).is_some_and(|c| c.number != number) {
                tx.update::<Connection>(l, |c| c.number = number.clone())?;
                changed = true;
            }
        }
    }
    Ok(changed)
}

/// Whether a fluid line that `other` names holds what `number` prints on `page` under the line-tag `scheme`.
fn held(
    tx: &TxBuilder<'_>,
    page: Id<Page>,
    number: &NumberSpec,
    scheme: bool,
    other: impl Fn(Id<Connection>) -> bool,
) -> bool {
    let on = tx.get::<Page>(page);
    let tag = |n: u32| ew_derive::counter_tag(on.as_deref(), n);
    tx.iter::<Connection>()
        .iter()
        .filter(|c| matches!(c.kind, ConnectionKind::Fluid(_)) && other(c.id))
        .any(|c| match (&c.number, number) {
            (NumberSpec::Assigned(a), NumberSpec::Assigned(n)) => {
                c.page == Some(page) && a.counter == n.counter
            }
            (NumberSpec::Assigned(a), NumberSpec::Frozen(t)) if scheme => c
                .page
                .and_then(|p| tx.get::<Page>(p))
                .is_some_and(|p| ew_derive::counter_tag(Some(&p), a.counter) == t.as_str()),
            (NumberSpec::Frozen(s), NumberSpec::Assigned(n)) => s.as_str() == tag(n.counter),
            (NumberSpec::Frozen(s), NumberSpec::Frozen(t)) => s == t,
            _ => false,
        })
}
