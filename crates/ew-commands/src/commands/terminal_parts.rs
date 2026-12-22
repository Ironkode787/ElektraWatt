// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal drawn in parts over several fluid pages (doc 11 §3.2, *A terminal over several pages*):
//! `valve_terminal.draw_parts` (`DrawParts`) gives the terminal's boxes their beginnings, moves each valve into the
//! part that holds its position with its tubes kept as pairs of interruption points, and lets the pages it left
//! empty go.

use std::collections::BTreeSet;
use std::ops::Range;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::MlText;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, Endpoint, Function, FunctionKind, IpDirection, Kind, Page, PageType,
    Representation,
};
use ew_units::Pt2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::assembly::{cells_in, is_valve_device, reps_on, seat_reps, slotted_boxes, supply_of, unfit_box};
use crate::command::{Command, Outcome};
use crate::commands::{DeletePages, KeepAsIps, MoveReps};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{MlTextS, UuidS};
use crate::tx::TxBuilder;
use crate::words;

/// The key of the notice by which `rep.move` names a pair of interruption points it makes: a moved valve's tubes are
/// said by this command's own lines instead.
const PAIR: &str = "notice-rep-move-keep-pair";

/// One part of [`DrawParts`]: where it begins and the page it stands on.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartAt {
    /// The position it begins at, from 1: a cell of the terminal, counted as `terminal_cells` lists them.
    pub first: u32,
    /// The fluid page it stands on; absent: a new page made straight after the page of the part before (of the first
    /// part, after the page its box stands on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub page: Option<Id<Page>>,
    /// The new page's folio number; absent: the first number after the page before that no page prints (a sub-page
    /// 202.1 leaves 202 free), inside its section's range, as a card's further pages are numbered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// The new page's title; absent: the title of the page before.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
}

/// `valve_terminal.draw_parts` (`DrawParts`, doc 11 §3.2, *A terminal over several pages*, rule 7): draws a valve
/// terminal drawn as its positions in the parts `parts`, each beginning at its `first`; one part draws it in one box
/// again, its box without a first position (Join the drawing).
///
/// In this order: the parts are checked (refused whole, below); the new pages are made; the terminal's boxes in ID
/// order take the beginnings in order, a box moving to its part's page where it stood on another (at the first part's
/// place, moved inside that page's drawing area by whole grid steps), a box made for each part beyond them (a copy of
/// the first), a box left over deleted; each valve seated in a box whose cell now stands on another page moves into
/// it there (`rep.move` with `keep`: a tube whose other end stays behind is kept as a pair of interruption points, and
/// a tube that runs through such a pair to an end on the page the valve goes to is drawn whole there again, the pair
/// going); every part is seated (`seat_reps`); each page a part or a valve left that then holds nothing at all goes,
/// as `rep.move_shares` lets one go; a new page made as the first free number after the page before takes a lower
/// number such a page gave up where that is now the first free one, so that no gap stays where the page left was.
///
/// Refused: a device drawn as its positions on no fluid page; parts that do not begin at 1 and rise within the cells;
/// a page that is no fluid page; two parts on one page; a part that would leave its page's drawing area or stand on
/// another box (how many fit is said); a folio another page has, no free number for a new page, and a tube that
/// cannot be kept, as `page.create` and `rep.move` refuse them. Bulk: previewed, one undo step. Outcome: the
/// terminal, with a line per part, per valve that changes page, per tube kept or drawn whole again and per page that
/// goes.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawParts {
    /// The valve terminal.
    #[schemars(with = "UuidS")]
    pub terminal: Id<Device>,
    /// The parts, in the order of their beginnings, at least one.
    pub parts: Vec<PartAt>,
    /// The interruption points that keep a tube whose other end stays behind, as `rep.move`'s `keep`; absent: such a
    /// tube is refused as `rep.move` refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<KeepAsIps>,
}

/// The cells a part holds that begins at `first` (from 1) before the part beginning at `next`, of `n` cells.
fn part_range(first: u32, next: Option<u32>, n: usize) -> Range<usize> {
    let at = |f: u32| usize::try_from(f.saturating_sub(1)).map_or(n, |s| s.min(n));
    at(first)..next.map_or(n, at)
}

/// Whether page `page` is a fluid page.
fn is_fluid_page(tx: &TxBuilder<'_>, page: Id<Page>) -> bool {
    tx.get::<Page>(page).is_some_and(|p| p.kind == PageType::Fluid)
}

/// The printed folio of page `page`.
fn folio(tx: &TxBuilder<'_>, page: Id<Page>) -> String {
    words::folio(tx, page).unwrap_or_default()
}

/// The first folio number after page `before` that no page prints, in its section's range, as a card's further pages
/// are numbered ([`ew_derive::free_folios_after`]); `None` where the range has none left.
fn first_free_after(tx: &mut TxBuilder<'_>, before: Id<Page>) -> Result<Option<u32>, CmdError> {
    let q = ew_derive::Q::new(tx.planning_model()?);
    Ok(ew_derive::free_folios_after(&q, before, 1).and_then(|f| f.first().copied()))
}

impl Command for DrawParts {
    const NAME: &'static str = "valve_terminal.draw_parts";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let t = self.terminal;
        tx.require::<Device>(t)?;
        let name = words::device(tx, t);
        let boxes = slotted_boxes(tx, t);
        let Some(first_box) = boxes
            .iter()
            .find(|(r, _, _)| is_fluid_page(tx, r.page))
            .map(|b| b.0.clone())
        else {
            return tx.reject(text!("refusal-parts-not-drawn", name));
        };
        let cells = cells_in(tx, t);
        let n = cells.len();
        let firsts: Vec<u32> = self.parts.iter().map(|p| p.first).collect();
        let rising = firsts.first() == Some(&1)
            && firsts.windows(2).all(|w| w[0] < w[1])
            && firsts.iter().all(|f| usize::try_from(*f).is_ok_and(|f| f <= n));
        if !rising {
            return tx.reject(text!("refusal-parts-order", name, n.to_string()));
        }
        let mut seen: BTreeSet<Id<Page>> = BTreeSet::new();
        for page in self.parts.iter().filter_map(|p| p.page) {
            tx.require::<Page>(page)?;
            if !is_fluid_page(tx, page) {
                return tx.reject(text!("refusal-parts-not-fluid", folio(tx, page)));
            }
            if !seen.insert(page) {
                return tx.reject(text!("refusal-parts-one-page", name, folio(tx, page)));
            }
        }
        let ranges: Vec<Range<usize>> = (0..firsts.len())
            .map(|k| part_range(firsts[k], firsts.get(k + 1).copied(), n))
            .collect();

        // What stands in the boxes before anything changes: each seated valve symbol with its cell, the supply's with
        // none; and the pages the boxes stand on.
        let mut seated: Vec<(Id<Representation>, Option<usize>)> = Vec::new();
        for (b, frame, held) in &boxes {
            for i in held.clone() {
                let Some(valve) = cells[i].2.filter(|h| is_valve_device(tx, *h)) else {
                    continue;
                };
                for r in reps_on(tx, valve, b.page, true) {
                    if !seated.iter().any(|(s, _)| *s == r.id) {
                        seated.push((r.id, Some(i)));
                    }
                }
            }
            if held.start == 0 && !frame.cuts().0 {
                let supply = supply_of(tx, t)
                    .map(|f| tx.reps_of_function(f))
                    .unwrap_or_default();
                for r in supply.into_iter().filter_map(|r| tx.get::<Representation>(r)) {
                    if r.page == b.page && r.box_.is_none() && !seated.iter().any(|(s, _)| *s == r.id) {
                        seated.push((r.id, None));
                    }
                }
            }
        }
        let mut left: BTreeSet<Id<Page>> = boxes.iter().map(|(b, _, _)| b.page).collect();

        // The pages: each part's, a new one made straight after the page before.
        let mut part_notices: Vec<Text> = Vec::new();
        let mut pages: Vec<Id<Page>> = Vec::new();
        let mut made: Vec<bool> = Vec::new();
        // Whether a page made took the first free number after the page before: such a page takes a lower one a page
        // this step empties gives up (below).
        let mut next: Vec<bool> = Vec::new();
        for part in &self.parts {
            if let Some(page) = part.page {
                pages.push(page);
                made.push(false);
                next.push(false);
                continue;
            }
            let before = pages.last().copied().unwrap_or(first_box.page);
            let free = first_free_after(tx, before)?;
            let Some(number) = part.number.or(free) else {
                return tx.reject(text!("refusal-parts-no-folio", folio(tx, before), name));
            };
            let (out, page) = super::device::page_after(tx, before, Some(number), &part.title, None)?;
            part_notices.extend(out.notices);
            pages.push(page);
            made.push(true);
            next.push(free == Some(number));
        }

        // The boxes in ID order take the beginnings in order: where a box moves to another page, and every box made
        // for a part beyond them, at the first part's place moved inside the page's drawing area.
        let anchor = first_box.pos;
        let one = self.parts.len() == 1;
        let place = |tx: &mut TxBuilder<'_>, page: Id<Page>, k: usize| -> Result<Pt2, CmdError> {
            let pitch = first_box
                .box_
                .as_ref()
                .and_then(|b| b.slots.as_ref())
                .map(|s| s.pitch)
                .unwrap_or_default();
            let q = ew_derive::Q::new(tx.planning_model()?);
            let Some(room) = ew_derive::PartRoom::on_page(&q, page, Some(t)) else {
                return Ok(anchor);
            };
            let frame = ew_derive::SlotFrame::new(room.grid(), anchor, pitch).part(&ranges[k], n);
            Ok(room.inside(&frame, ranges[k].len()))
        };
        for (k, (b, _, _)) in boxes.iter().enumerate() {
            let Some(page) = pages.get(k).copied() else {
                tx.delete((Kind::Representation, b.id.cast()))?;
                continue;
            };
            let pos = if b.page == page {
                b.pos
            } else {
                place(tx, page, k)?
            };
            let mut next = (**b).clone();
            next.page = page;
            next.pos = pos;
            if let Some(slots) = next.box_.as_mut().and_then(|x| x.slots.as_mut()) {
                slots.first_position = (!one).then_some(firsts[k]);
            }
            crate::geometry::require_rep_on_grid(tx, page, &next, "/parts")?;
            tx.put(next);
        }
        for (k, page) in pages.iter().copied().enumerate().skip(boxes.len()) {
            let mut next = (*first_box).clone();
            next.id = tx.mint();
            next.v = 1;
            next.page = page;
            next.pos = place(tx, page, k)?;
            next.source_ref = None;
            next.locked = false;
            if let Some(slots) = next.box_.as_mut().and_then(|x| x.slots.as_mut()) {
                slots.first_position = Some(firsts[k]);
            }
            crate::geometry::require_rep_on_grid(tx, page, &next, "/parts")?;
            tx.insert(next)?;
        }

        // Each valve, and the supply, whose cell now stands on another page moves into it there, in cell order.
        let home = |i: Option<usize>| -> Id<Page> {
            let i = i.unwrap_or(0);
            pages[ranges.iter().rposition(|r| r.start <= i).unwrap_or(0)]
        };
        seated.sort_by_key(|(r, i)| (i.map_or(0, |i| i + 1), *r));
        let mut valves_moved: Vec<(usize, Id<Device>, Id<Page>)> = Vec::new();
        let mut valve_notices: Vec<Text> = Vec::new();
        let mut tube_notices: Vec<Text> = Vec::new();
        for (rep, cell) in seated {
            let Some(r) = tx.get::<Representation>(rep) else {
                continue;
            };
            let to = home(cell);
            if r.page == to {
                continue;
            }
            // A valve drawn on that page already keeps that drawing; this one stays where it is.
            let device = r
                .functions
                .first()
                .and_then(|f| tx.get::<Function>(*f))
                .and_then(|f| f.device);
            if let Some(d) = device.filter(|_| cell.is_some())
                && !reps_on(tx, d, to, true).is_empty()
            {
                continue;
            }
            let (whole, along) = rejoin(tx, &r, to)?;
            tube_notices.extend(whole);
            let at = point_in(tx, t, rep, cell, to).unwrap_or(r.pos);
            let delta = crate::geometry::sub(at, r.pos).unwrap_or(Pt2::ORIGIN);
            let moved = MoveReps {
                reps: std::iter::once(rep).chain(along).collect(),
                delta,
                page: Some(to),
                steps: None,
                items: Vec::new(),
                routes: Vec::new(),
                connect: Vec::new(),
                into: None,
                keep: self.keep.clone(),
            }
            .run_move(tx)?;
            valve_notices.extend(moved.notices.into_iter().filter(|x| x.key() != PAIR));
            left.insert(r.page);
            if let (Some(i), Some(d)) = (cell, device) {
                valves_moved.push((i, d, to));
            }
        }
        seat_reps(tx, t)?;

        // Each page left that holds nothing at all goes.
        let mut page_notices: Vec<Text> = Vec::new();
        let empty: Vec<Id<Page>> = left
            .into_iter()
            .filter(|p| !pages.contains(p) && super::card_move::holds_nothing(tx, *p))
            .collect();
        let mut freed: BTreeSet<u32> = BTreeSet::new();
        for page in &empty {
            let printed = folio(tx, *page);
            if let Some(p) = tx.get::<Page>(*page)
                && printed == p.folio.number.to_string()
            {
                freed.insert(p.folio.number);
            }
            page_notices.push(text!("notice-move-shares-page-goes", printed));
        }
        if !empty.is_empty() {
            DeletePages {
                pages: empty,
                delete_devices: false,
            }
            .run(tx)?;
        }
        // A page made as the first free number after the page before takes a number a page that went gave up where it is
        // now the first free one after it: a part moved to a new page after 213 from 214, which it stood on alone, goes
        // on a new 214, not on 215 beside a gap.
        for k in 0..pages.len() {
            if !next[k] {
                continue;
            }
            let before = if k == 0 { first_box.page } else { pages[k - 1] };
            let Some(free) = first_free_after(tx, before)?.filter(|n| freed.contains(n)) else {
                continue;
            };
            let mut page = (*tx.require::<Page>(pages[k])?).clone();
            if free < page.folio.number {
                page.folio.number = free;
                tx.put(page);
            }
        }
        for (k, range) in ranges.iter().enumerate() {
            let (what, page) = (ew_derive::part_positions(range), folio(tx, pages[k]));
            part_notices.push(if made[k] {
                text!("notice-parts-part-new", what, page)
            } else {
                text!("notice-parts-part", what, page)
            });
        }
        for (i, d, to) in valves_moved {
            valve_notices.push(text!(
                "notice-parts-valve-moves",
                cells[i].1.to_string(),
                words::device(tx, d),
                folio(tx, to)
            ));
        }
        if let Some((page, fit, held)) = unfit_box(tx, t)? {
            return tx.reject(no_room(&held, name, folio(tx, page), fit));
        }
        tube_notices.extend(kept_tubes(tx)?);
        let mut outcome = Outcome::primary((Kind::Device, t.cast()));
        outcome.notices = part_notices;
        outcome.notices.extend(valve_notices);
        outcome.notices.extend(tube_notices);
        outcome.notices.extend(page_notices);
        Ok(outcome)
    }
}

/// Rule 8's sentence for a part holding the cells `held` of terminal `name` that does not fit on page `folio` where it
/// stands, with how many of them do ("Positions 9–16 of -201K1 do not fit on 202 where the part stands: 7 do."): the
/// command's refusal, and the reason a window entry that would draw such a part is greyed with.
pub fn no_room(held: &Range<usize>, name: impl Into<TextArg>, folio: String, fit: usize) -> Text {
    if held.len() == 1 {
        text!(
            "refusal-parts-no-room-one",
            (held.start + 1).to_string(),
            name.into(),
            folio
        )
    } else {
        text!(
            "refusal-parts-no-room",
            ew_derive::part_positions(held),
            name.into(),
            folio,
            fit.to_string()
        )
    }
}

/// Where valve or supply symbol `rep` of terminal `t` stands in its cell `cell` (the supply end for `None`) in the
/// part on page `to`, as the boxes stand now.
fn point_in(
    tx: &TxBuilder<'_>,
    t: Id<Device>,
    rep: Id<Representation>,
    cell: Option<usize>,
    to: Id<Page>,
) -> Option<Pt2> {
    let r = tx.get::<Representation>(rep)?;
    let (_, frame, held) = slotted_boxes(tx, t)
        .into_iter()
        .find(|(b, _, held)| b.page == to && cell.is_none_or(|i| held.contains(&i)))?;
    let Some(i) = cell else {
        return Some(frame.supply_at());
    };
    let extent = tx
        .get::<ew_schema::LibCopy<ew_schema::SymbolDef>>(r.symbol)
        .and_then(|s| ew_derive::graphics_x_extent(&s.item));
    Some(frame.valve_at(i - held.start, extent))
}

/// A fluid line's far end in words: a connection point as the lists print it, else the end in words.
fn end_words(q: &ew_derive::Q, tx: &TxBuilder<'_>, end: &Endpoint) -> ew_l10n::TextArg {
    match end {
        Endpoint::Cp(f, i) => ew_derive::cp_label(q, ew_derive::CpRef::new(*f, *i)).into(),
        other => words::endpoint(tx, other).into(),
    }
}

/// Rule 9's second case: each tube of the valve symbol `rep` that runs through a pair of interruption points to an end
/// on page `to`, where the valve goes, is drawn whole there again: the pair and the line at the valve's side go, and
/// the far line ends at the valve's port with its own number, its route dropped for Route to draw; the tube's values
/// and the valve end's fitting go over to it by N-FL-7 (`tube_values`). A line per tube.
///
/// A pair that joins more than these two lines (its source has another target) stays, which a line says, as does one
/// whose source stands on another page than `to`: its target point goes along with the valve where it stands at the
/// valve's port, as a cut puts it (the second value: the symbols that go along); one that stands apart is left to
/// `rep.move`, which keeps its line through a pair of its own.
fn rejoin(
    tx: &mut TxBuilder<'_>,
    rep: &Representation,
    to: Id<Page>,
) -> Result<(Vec<Text>, Vec<Id<Representation>>), CmdError> {
    let (mut out, mut along) = (Vec::new(), Vec::new());
    for cp in crate::geometry::rep_cps(tx, rep) {
        let end = Endpoint::Cp(cp.function, cp.idx);
        for cid in tx.connections_at(EndpointKey::Cp(cp.function, cp.idx)) {
            let Some(near) = tx.get::<Connection>(cid) else {
                continue;
            };
            if near.page != Some(rep.page) || !matches!(near.kind, ConnectionKind::Fluid(_)) {
                continue;
            }
            let other = if near.a == end { &near.b } else { &near.a };
            let Endpoint::Cp(target, target_idx) = other else {
                continue;
            };
            let Some(FunctionKind::Ip(spec)) = tx.get::<Function>(*target).map(|f| f.kind.clone()) else {
                continue;
            };
            if spec.direction != IpDirection::Target {
                continue;
            }
            let model = tx.planning_model()?.clone();
            let q = ew_derive::Q::new(&model);
            let pairing = q.get::<ew_derive::IpPairingQ>(());
            let whole = pairing.pair_of(*target).and_then(|source| {
                let at_point = [*target, source].map(|f| tx.connections_of_function(f));
                let ([_], [far]) = (at_point[0].as_slice(), at_point[1].as_slice()) else {
                    return None;
                };
                let far = tx.get::<Connection>(*far).filter(|c| c.page == Some(to))?;
                Some((source, far))
            });
            let Some((source, far)) = whole else {
                let at_port = crate::geometry::cp_position(tx, *target, *target_idx, rep.page)
                    == crate::geometry::cp_position(tx, cp.function, cp.idx, rep.page);
                if at_port && tx.connections_of_function(*target).len() == 1 {
                    along.extend(
                        tx.reps_of_function(*target)
                            .into_iter()
                            .filter(|r| tx.get::<Representation>(*r).is_some_and(|r| r.page == rep.page)),
                    );
                    let on_to = pairing
                        .partners(*target)
                        .iter()
                        .any(|s| pairing.ips.get(s).is_some_and(|s| s.page == Some(to)));
                    if on_to {
                        out.push(text!(
                            "notice-parts-tube-pair-stays",
                            end_words(&q, tx, &end),
                            spec.name.to_string()
                        ));
                    }
                }
                continue;
            };
            let at_a = matches!(&far.a, Endpoint::Cp(f, _) if *f == source);
            let far_end = if at_a { far.b.clone() } else { far.a.clone() };
            let (listed, far_words, port) = (
                ew_derive::tube_tag(&q, near.id),
                end_words(&q, tx, &far_end),
                end_words(&q, tx, &end),
            );
            tx.update::<Connection>(far.id, |w| {
                if at_a {
                    w.a = end.clone();
                } else {
                    w.b = end.clone();
                }
                w.route.clear();
            })?;
            let mut gone = vec![(Kind::Connection, cid.cast())];
            for f in [*target, source] {
                gone.extend(
                    tx.reps_of_function(f)
                        .into_iter()
                        .map(|r| (Kind::Representation, r.cast())),
                );
                gone.push((Kind::Function, f.cast()));
            }
            tx.delete_many(&gone)?;
            let page = folio(tx, to);
            out.push(if listed.is_empty() {
                text!(
                    "notice-parts-tube-whole-plain",
                    port,
                    far_words,
                    page,
                    spec.name.to_string()
                )
            } else {
                text!(
                    "notice-parts-tube-whole",
                    listed,
                    far_words,
                    page,
                    spec.name.to_string()
                )
            });
        }
    }
    Ok((out, along))
}

/// Rule 9's first case, said once the tubes are numbered: each tube this step kept as a pair of interruption points
/// (a target point it made, on a fluid line), by the number it had, its far end, the pair and the number it has now, that
/// of the line on the valve's new page (N-FL-5 numbers it here as at the commit).
fn kept_tubes(tx: &mut TxBuilder<'_>) -> Result<Vec<Text>, CmdError> {
    // A number of one's own first, which goes on with its tube (N-FL-7).
    crate::normalise::Normaliser::run(&crate::normalise::TubeValues, tx)?;
    crate::normalise::Normaliser::run(&crate::normalise::TubeTags, tx)?;
    let mut made: Vec<(Id<Function>, ew_schema::IpSpec)> = tx
        .changed_of(Kind::Function)
        .into_iter()
        .filter(|k| tx.is_new(k))
        .filter_map(|k| tx.get::<Function>(k.1.cast()))
        .filter_map(|f| match &f.kind {
            FunctionKind::Ip(spec) => Some((f.id, spec.clone())),
            _ => None,
        })
        .collect();
    made.sort_by_key(|(f, _)| *f);
    let line_at = |tx: &TxBuilder<'_>, f: Id<Function>| {
        tx.connections_of_function(f)
            .into_iter()
            .filter_map(|c| tx.get::<Connection>(c))
            .find(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
    };
    let mut out = Vec::new();
    for (target, spec) in made.iter().filter(|(_, s)| s.direction == IpDirection::Target) {
        let Some(source) = made
            .iter()
            .find(|(_, s)| s.name == spec.name && s.direction == IpDirection::Source)
            .map(|(f, _)| *f)
        else {
            continue;
        };
        let (Some(joined), Some(stays)) = (line_at(tx, *target), line_at(tx, source)) else {
            continue;
        };
        let at = |c: &Connection, f: Id<Function>| -> Endpoint {
            if matches!(&c.a, Endpoint::Cp(x, _) if *x == f) {
                c.b.clone()
            } else {
                c.a.clone()
            }
        };
        let (valve_end, far_end) = (at(&joined, *target), at(&stays, source));
        let model = tx.planning_model()?.clone();
        let q = ew_derive::Q::new(&model);
        let before = ew_derive::Q::new(tx.base_model());
        let was = ew_derive::tube_tag(&before, stays.id);
        let now = ew_derive::tube_tag(&q, joined.id);
        let (port, far) = (end_words(&q, tx, &valve_end), end_words(&q, tx, &far_end));
        out.push(if now == was {
            text!("notice-parts-tube-pair-plain", port, far, spec.name.to_string())
        } else {
            text!("notice-parts-tube-pair", was, far, spec.name.to_string(), now)
        });
    }
    Ok(out)
}
