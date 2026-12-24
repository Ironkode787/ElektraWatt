// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable's mark placed with its cores: when drawn wires become a cable's cores in one command (`cable.create`
//! and `conductor.add` with `wires`, the Cable form), each page they lie on gets the cable's mark at once, a wire
//! marker listing them that the page draws as the cable's mark (`ew-scene`, "Cable marks"). A bus line that a cable
//! carries (`bus.cable.set`) gets the mark the same way, listed as a core is, placed across the middle of the
//! line's longest run ([`bus_placement`]).
//!
//! - **A page with a mark of the cable** already (a marker listing its cores and no other wire) takes the new cores that
//!   mark's line crosses into its list, and those without a route; a core that a mark of the cable lists already stays
//!   where it is. A person's annotation that lists a core beside other wires is no mark of the cable, so its core gets one.
//! - **Each other core** is crossed by a mark of its own cable placed for it, and a core that does not run beside those a
//!   mark crosses by a further one, until each core with a straight run on the page is crossed once (doc 08 §7.2).
//! - **The place** of a mark ([`placements`]): from the stored routes of the cores on the page (a connection without a route
//!   is left out), for a horizontal line across their vertical segments and for a vertical line across their
//!   horizontal ones, the stretch between two consecutive segment ends that the most cores run through side by side;
//!   the most cores first (two on one line, from one pin, are one there: their names would print over each other; three
//!   or more in a stretch too short for a mark count one fewer, so that all but one with room go before them), then a
//!   stretch no other wire of the page runs along, then one of at least [`CABLE_MARK_ROOM`], then the horizontal line
//!   (across vertical wires, as panel builders mostly draw it), then the longer stretch. The mark stands in that
//!   stretch's middle, its cores listed in the order the line crosses them. No stretch any core runs through: no mark.
//! - **After a move** ([`follow_moves`], doc 06 §3.6) wire annotations and cable marks follow their wires on the same
//!   page and across pages: when all listed wires move together the mark follows by the same displacement, otherwise it
//!   stays across the wires it still crosses or moves to the nearest crossing place; a core or bus line no longer
//!   crossed by a mark of its cable gets one by the same rule, and the drawn page chooses among the mark's places (doc
//!   06a §6.1).

use std::collections::{BTreeMap, BTreeSet};

use ew_drafting::consts::CABLE_MARK_ROOM;
use ew_ids::Id;
use ew_schema::{
    Conductor, Connection, ConnectionKind, Device, Extra, MarkerField, Page, PageItem, PageItemKind,
    WireMarker,
};
use ew_units::{Angle2, Nm, Pt2};

use crate::error::CmdError;
use crate::kept::{MarkPlace, MarkPlaces};
use crate::tx::TxBuilder;

/// Places or extends the marks of `cable` for the connections `wires` that just became its cores (module
/// documentation). The marks made, each with the places it may take.
pub(crate) fn mark_cores(
    tx: &mut TxBuilder<'_>,
    cable: Id<Device>,
    wires: &[Id<Connection>],
) -> Result<Vec<MarkPlaces>, CmdError> {
    let mut made = Vec::new();
    let mut by_page: BTreeMap<Id<Page>, Vec<Id<Connection>>> = BTreeMap::new();
    for w in wires {
        if let Some(page) = tx.get::<Connection>(*w).and_then(|c| c.page)
            && !(tx.markers_of_connection(*w).into_iter())
                .filter_map(|i| Some(tx.get::<PageItem>(i)?.kind.wire_marker()?.clone()))
                .any(|m| marks_cable(tx, &m, cable))
        {
            by_page.entry(page).or_default().push(*w);
        }
    }
    for (page, cores) in by_page {
        let marks: Vec<(Id<PageItem>, WireMarker)> = (tx.page_items_on_page(page).into_iter())
            .filter_map(|i| Some((i, tx.get::<PageItem>(i)?.kind.wire_marker()?.clone())))
            .filter(|(_, m)| marks_cable(tx, m, cable))
            .collect();
        let mut routes: Vec<(Id<Connection>, Vec<Pt2>)> = cores
            .iter()
            .filter_map(|c| Some((*c, tx.get::<Connection>(*c)?.route.clone())))
            .collect();
        let page_wires: Vec<(Id<Connection>, Vec<Pt2>)> = (tx.connections_on_page(page).into_iter())
            .filter_map(|c| Some((c, tx.get::<Connection>(c)?.route.clone())))
            .collect();
        let bus = cores.iter().all(|c| {
            tx.get::<Connection>(*c)
                .is_some_and(|c| matches!(c.kind, ConnectionKind::Bus(_)))
        });
        // The cores that join a mark: those its line crosses; a bus line and a core without a route the first one.
        if let Some((first, _)) = marks.first() {
            let mut joined: BTreeMap<Id<PageItem>, Vec<Id<Connection>>> = BTreeMap::new();
            routes.retain(|(c, pts)| {
                let mark = if bus || pts.len() < 2 {
                    Some(first)
                } else {
                    (marks.iter())
                        .find(|(_, m)| {
                            ew_drafting::marks::crossing(pts, m.at, m.angle != Angle2(90_000)).is_some()
                        })
                        .map(|(i, _)| i)
                };
                if let Some(mark) = mark {
                    joined.entry(*mark).or_default().push(*c);
                }
                mark.is_none()
            });
            for (mark, cores) in joined {
                tx.update::<PageItem>(mark, |item| {
                    if let PageItemKind::WireMarker(m) = &mut item.kind {
                        m.connections.extend(cores.iter().copied());
                    }
                })?;
            }
        }
        // Each place crosses one core at least, so the cores left grow fewer.
        loop {
            let places = if bus {
                bus_placement(&routes).into_iter().collect()
            } else {
                placements(&routes, &page_wires)
            };
            let Some((at, angle, connections)) = places.first().cloned() else {
                break;
            };
            routes.retain(|(c, _)| !connections.contains(c));
            let id = tx.mint::<PageItem>();
            tx.insert(PageItem {
                id,
                v: 1,
                page,
                layer: None,
                kind: PageItemKind::WireMarker(WireMarker {
                    connections,
                    at,
                    angle,
                    fields: vec![MarkerField::Csa, MarkerField::Colour],
                    tag_at: None,
                    extra: Extra::new(),
                }),
                extra: Extra::new(),
            })?;
            made.push(MarkPlaces {
                page,
                mark: id,
                places,
            });
        }
    }
    Ok(made)
}

/// The cable that carries a connection of kind `kind`.
pub(crate) fn cable_of(tx: &TxBuilder<'_>, kind: &ConnectionKind) -> Option<Id<Device>> {
    match kind {
        ConnectionKind::Core(k) => tx.get::<Conductor>(*k).map(|c| c.cable),
        ConnectionKind::Bus(line) => line.cable,
        _ => None,
    }
}

/// Whether `m` is a mark of `cable`: every wire of the project it lists is a core or a bus line of that cable.
fn marks_cable(tx: &TxBuilder<'_>, m: &WireMarker, cable: Id<Device>) -> bool {
    let mut listed = (m.connections.iter()).filter_map(|c| tx.get::<Connection>(*c));
    let of = |c: &Connection| cable_of(tx, &c.kind) == Some(cable);
    listed.next().is_some_and(|c| of(&c)) && listed.all(|c| of(&c))
}

/// Whether `m` is a cable's mark: every connection it lists is a core or a bus line of one cable
/// (`ew_derive::cable_mark`), reading each connection's cable from `cable`.
pub(crate) fn is_cable_mark_by<K: Eq>(
    m: &WireMarker,
    mut cable: impl FnMut(Id<Connection>) -> Option<K>,
) -> bool {
    let mut of: Option<K> = None;
    for c in &m.connections {
        let Some(k) = cable(*c) else {
            return false;
        };
        match &of {
            Some(prev) if *prev != k => return false,
            None => of = Some(k),
            _ => {}
        }
    }
    of.is_some()
}

/// Whether `m` is a cable's mark on `tx` (`ew_derive::cable_mark`).
pub(crate) fn is_cable_mark(tx: &TxBuilder<'_>, m: &WireMarker) -> bool {
    is_cable_mark_by(m, |c| tx.get::<Connection>(c).and_then(|c| cable_of(tx, &c.kind)))
}

/// Whether a wire marker `m` (which is no cable's mark, `cable_mark == false`) is a person's wire annotation that goes
/// with moved devices: it lists at least one wire and every wire it lists moves (`moves`).
pub fn annotation_follows(
    m: &WireMarker,
    cable_mark: bool,
    mut moves: impl FnMut(Id<Connection>) -> bool,
) -> bool {
    !cable_mark && !m.connections.is_empty() && m.connections.iter().all(|c| moves(*c))
}

/// Whether routed connection `c` crosses the line of wire marker `m`.
fn crosses(c: &Connection, m: &WireMarker) -> bool {
    c.route.len() >= 2 && ew_drafting::marks::crossing(&c.route, m.at, m.angle != Angle2(90_000)).is_some()
}

/// The nearest place to `from` where a mark's line crosses every routed connection in `routes` (preferring
/// `prefer_horizontal` on ties); `None` when no horizontal or vertical line crosses all of them.
fn nearest_place_crossing_all(
    routes: &[(Id<Connection>, Vec<Pt2>)],
    from: Pt2,
    prefer_horizontal: bool,
) -> Option<(Pt2, Angle2)> {
    if routes.is_empty() || routes.iter().any(|(_, pts)| pts.len() < 2) {
        return None;
    }
    let mut best: Option<((i128, bool), Pt2, Angle2)> = None;
    for horizontal in [true, false] {
        let own = segments(routes, horizontal);
        let mut ends: Vec<i64> = own.iter().flat_map(|s| [s.2, s.3]).collect();
        ends.sort_unstable();
        ends.dedup();
        let angle = if horizontal { Angle2::ZERO } else { Angle2(90_000) };
        let target_along = if horizontal { from.y.0 } else { from.x.0 };
        for w in ends.windows(2) {
            let (lo, hi) = (w[0], w[1]);
            let mut crossed: Vec<(i64, Id<Connection>)> = Vec::new();
            for (id, across, seg_lo, seg_hi) in &own {
                if *seg_lo <= lo && hi <= *seg_hi && !crossed.iter().any(|(_, c)| c == id) {
                    crossed.push((*across, *id));
                }
            }
            if crossed.len() != routes.len() {
                continue;
            }
            crossed.sort();
            let first = crossed.first().map_or(0, |c| c.0);
            let last = crossed.last().map_or(0, |c| c.0);
            let centre = first + (last - first) / 2;
            let margin = ((hi - lo) / 2).min(APART);
            let along = target_along.clamp(lo + margin, hi - margin);
            let at = if horizontal {
                Pt2::new(Nm(centre), Nm(along))
            } else {
                Pt2::new(Nm(along), Nm(centre))
            };
            if !routes
                .iter()
                .all(|(_, pts)| ew_drafting::marks::crossing(pts, at, horizontal).is_some())
            {
                continue;
            }
            let dist = (i128::from(at.x.0) - i128::from(from.x.0)).abs()
                + (i128::from(at.y.0) - i128::from(from.y.0)).abs();
            let key = (dist, horizontal != prefer_horizontal);
            if best.is_none_or(|(b, _, _)| key < b) {
                best = Some((key, at, angle));
            }
        }
    }
    best.map(|(_, at, angle)| (at, angle))
}

/// The places a moved wire annotation `id` may take on its page (keeping its listed connections in the person's own
/// order): where it stands first when its line crosses all of its routed wires there, then the places of [`placements`]
/// that cross all of them, at most [`PLACES`]. When where it stands misses a wire, it moves to the first place that
/// crosses them all.
fn annotation_places(tx: &mut TxBuilder<'_>, id: Id<PageItem>) -> Result<Option<MarkPlaces>, CmdError> {
    let Some(item) = tx.get::<PageItem>(id) else {
        return Ok(None);
    };
    let page = item.page;
    let PageItemKind::WireMarker(m) = &item.kind else {
        return Ok(None);
    };
    let routes: Vec<(Id<Connection>, Vec<Pt2>)> = m
        .connections
        .iter()
        .filter_map(|c| {
            let conn = tx.get::<Connection>(*c).filter(|c| c.page == Some(page))?;
            Some((*c, conn.route.clone()))
        })
        .collect();
    let routed: Vec<&(Id<Connection>, Vec<Pt2>)> = routes.iter().filter(|(_, pts)| pts.len() >= 2).collect();
    if routed.is_empty() {
        return Ok(None);
    }
    let page_wires: Vec<(Id<Connection>, Vec<Pt2>)> = (tx.connections_on_page(page).into_iter())
        .filter_map(|c| Some((c, tx.get::<Connection>(c)?.route.clone())))
        .collect();
    let horizontal = m.angle != Angle2(90_000);
    let stands = routed
        .iter()
        .all(|(_, pts)| ew_drafting::marks::crossing(pts, m.at, horizontal).is_some());
    let mut places: Vec<MarkPlace> = Vec::new();
    if stands {
        places.push((m.at, m.angle, m.connections.clone()));
    }
    for (at, angle, crossed) in placements(&routes, &page_wires) {
        if crossed.len() != routed.len() {
            continue;
        }
        if places.iter().any(|(a, g, _)| *a == at && *g == angle) {
            continue;
        }
        places.push((at, angle, m.connections.clone()));
        if places.len() >= PLACES {
            break;
        }
    }
    if !stands && let Some((at, angle, _)) = places.first() {
        let (at, angle) = (*at, *angle);
        tx.update::<PageItem>(id, |item| {
            if let PageItemKind::WireMarker(m) = &mut item.kind {
                (m.at, m.angle) = (at, angle);
            }
        })?;
    }
    Ok((!places.is_empty()).then_some(MarkPlaces {
        page,
        mark: id,
        places,
    }))
}

/// Updates every wire annotation and cable mark affected by the transaction's reported wires
/// ([`TxBuilder::wire_moved`], doc 06 §3.6 "What goes with what moves", rules 1 to 4):
///
/// 1. On the same page, when all listed wires moved whole by one displacement, the mark moves with them by that
///    displacement (once; not again if the command already moved it).
/// 2. On the same page otherwise, it stands where it is while still crossing every listed wire it crossed before, else
///    moves to the nearest place crossing all of them, else stays.
/// 3. To another page, a wire annotation moves when all its wires move to that page; any other mark stays and drops the
///    wires that left (going when left empty).
/// 4. Every reported core or cabled bus line that its cable mark no longer crosses (unless waiting on an interruption
///    point to settle) leaves that mark and gets a mark of its cable through [`mark_cores`]. One that no mark of the
///    cable named on this page before, though it had a run for one, gets none: a person deleted it.
///
/// Returns the marks with candidate places for [`crate::commands::move_keep::settle`] and the set of reported wires.
pub(crate) fn follow_moves(
    tx: &mut TxBuilder<'_>,
) -> Result<(Vec<MarkPlaces>, BTreeSet<Id<Connection>>), CmdError> {
    let moved = tx.take_moved_wires();
    if moved.is_empty() {
        return Ok((Vec::new(), BTreeSet::new()));
    }
    let before_conn = |tx: &TxBuilder<'_>, cid: Id<Connection>| {
        tx.base_row(&(ew_schema::Kind::Connection, cid.cast()))
            .and_then(|r| r.get::<Connection>().cloned())
    };
    let before_item = |tx: &TxBuilder<'_>, id: Id<PageItem>| {
        tx.base_row(&(ew_schema::Kind::PageItem, id.cast()))
            .and_then(|r| r.get::<PageItem>().cloned())
    };
    let mut marks: BTreeSet<Id<PageItem>> = BTreeSet::new();
    for &cid in moved.keys() {
        marks.extend(tx.markers_of_connection(cid));
    }
    let mut made = Vec::new();
    for id in marks {
        let Some(item) = tx.get::<PageItem>(id) else {
            continue;
        };
        let PageItemKind::WireMarker(m) = &item.kind else {
            continue;
        };
        let cable_mark = is_cable_mark(tx, m);
        let Some(was_item) = before_item(tx, id) else {
            // Newly inserted wire annotation (from Cut & Paste): settle its place on its page.
            if !cable_mark && let Some(places) = annotation_places(tx, id)? {
                made.push(places);
            }
            continue;
        };
        let PageItemKind::WireMarker(was_m) = &was_item.kind else {
            continue;
        };
        let old_page = was_item.page;
        let mut left_page: Vec<(Id<Connection>, Id<Page>)> = Vec::new();
        let mut stayed_page: Vec<Id<Connection>> = Vec::new();
        for &cid in &m.connections {
            match tx.get::<Connection>(cid).and_then(|c| c.page) {
                Some(p) if p != old_page => left_page.push((cid, p)),
                Some(_) => stayed_page.push(cid),
                None => {}
            }
        }
        // Rule 3: at least one listed wire moved to another page.
        if !left_page.is_empty() {
            let single_target = (stayed_page.is_empty() && left_page.len() == m.connections.len())
                .then(|| left_page[0].1)
                .filter(|to| left_page.iter().all(|(_, p)| p == to));
            if let Some(to) = single_target
                && annotation_follows(m, cable_mark, |_| true)
            {
                let common_delta = m
                    .connections
                    .first()
                    .and_then(|c| moved.get(c).copied().flatten())
                    .filter(|d| m.connections.iter().all(|c| moved.get(c) == Some(&Some(*d))));
                tx.update::<PageItem>(id, |item| {
                    item.page = to;
                    if let Some(d) = common_delta
                        && let Some(t) = crate::commands::items::translate_item(item, d)
                    {
                        *item = t;
                    }
                })?;
                if let Some(places) = annotation_places(tx, id)? {
                    made.push(places);
                }
            } else if stayed_page.is_empty() {
                tx.delete_many(&[(ew_schema::Kind::PageItem, id.cast())])?;
            } else {
                let gone: BTreeSet<Id<Connection>> = left_page.iter().map(|(c, _)| *c).collect();
                tx.update::<PageItem>(id, |item| {
                    if let PageItemKind::WireMarker(m) = &mut item.kind {
                        m.connections.retain(|c| !gone.contains(c));
                    }
                })?;
            }
            continue;
        }
        // Rule 1: on the same page, all listed wires moved whole by one displacement.
        let common_delta = (!m.connections.is_empty())
            .then(|| {
                m.connections
                    .first()
                    .and_then(|c| moved.get(c).copied().flatten())
            })
            .flatten()
            .filter(|d| m.connections.iter().all(|c| moved.get(c) == Some(&Some(*d))));
        if let Some(delta) = common_delta {
            if delta != Pt2::ORIGIN && m.at == was_m.at {
                tx.update::<PageItem>(id, |item| {
                    if let Some(t) = crate::commands::items::translate_item(item, delta) {
                        *item = t;
                    }
                })?;
            }
            continue;
        }
        // Rule 2: on the same page otherwise, stand where it is while crossing all wires it crossed before, else
        // go to the nearest place crossing all of them, else stay.
        let was_crossed: Vec<Id<Connection>> = was_m
            .connections
            .iter()
            .copied()
            .filter(|c| {
                before_conn(tx, *c).is_some_and(|bc| bc.page == Some(old_page) && crosses(&bc, was_m))
                    && tx
                        .get::<Connection>(*c)
                        .is_some_and(|nc| nc.page == Some(old_page))
            })
            .collect();
        if was_crossed.is_empty() {
            continue;
        }
        let still_all = was_crossed
            .iter()
            .all(|c| tx.get::<Connection>(*c).is_some_and(|nc| crosses(&nc, m)));
        if !still_all {
            let routes: Vec<(Id<Connection>, Vec<Pt2>)> = was_crossed
                .iter()
                .filter_map(|c| Some((*c, tx.get::<Connection>(*c)?.route.clone())))
                .collect();
            if let Some((at, angle)) = nearest_place_crossing_all(&routes, m.at, m.angle != Angle2(90_000)) {
                tx.update::<PageItem>(id, |item| {
                    if let PageItemKind::WireMarker(m) = &mut item.kind {
                        (m.at, m.angle) = (at, angle);
                    }
                })?;
            }
        }
    }
    // Rule 4: a core or cabled bus line that its cable mark no longer crosses leaves that mark and gets a mark of its
    // cable (`mark_cores`).
    let mut by_cable: BTreeMap<Id<Device>, Vec<Id<Connection>>> = BTreeMap::new();
    for &cid in moved.keys() {
        let Some(c) = tx.get::<Connection>(cid) else {
            continue;
        };
        let Some(cable) = cable_of(tx, &c.kind) else {
            continue;
        };
        if !tx.has_pending_point(cid) && c.route.len() >= 2 {
            for mid in tx.markers_of_connection(cid) {
                let Some(item) = tx.get::<PageItem>(mid) else {
                    continue;
                };
                let PageItemKind::WireMarker(m) = &item.kind else {
                    continue;
                };
                if Some(item.page) == c.page && is_cable_mark(tx, m) && !crosses(&c, m) {
                    if m.connections.iter().all(|x| *x == cid) {
                        tx.delete_many(&[(ew_schema::Kind::PageItem, mid.cast())])?;
                    } else {
                        tx.update::<PageItem>(mid, |item| {
                            if let PageItemKind::WireMarker(m) = &mut item.kind {
                                m.connections.retain(|x| *x != cid);
                            }
                        })?;
                    }
                }
            }
        }
        let left_bare = before_conn(tx, cid)
            .is_some_and(|was| was.page == c.page && was.route.windows(2).any(|w| w[0] != w[1]))
            && cable_in(tx.base_model(), cid) == Some(cable)
            && !has_mark(tx.base_model(), cid, true, false);
        if !left_bare {
            by_cable.entry(cable).or_default().push(cid);
        }
    }
    for (cable, wires) in by_cable {
        made.extend(mark_cores(tx, cable, &wires)?);
    }
    Ok((made, moved.into_keys().collect()))
}

/// The cable that carries the connection `wire` of `model`.
fn cable_in(model: &ew_model::Model, wire: Id<Connection>) -> Option<Id<Device>> {
    match &model.table::<Connection>().get(&wire)?.kind {
        ConnectionKind::Core(k) => Some(model.table::<Conductor>().get(k)?.cable),
        ConnectionKind::Bus(line) => line.cable,
        _ => None,
    }
}

/// Whether a mark on the page of the connection `wire` of `model` lists it: any mark, or its cable's alone (`of_cable`:
/// a person's annotation that lists a core beside other wires is none), and with `crossed` one whose line it crosses.
fn has_mark(model: &ew_model::Model, wire: Id<Connection>, of_cable: bool, crossed: bool) -> bool {
    let Some(c) = model.table::<Connection>().get(&wire) else {
        return false;
    };
    let Some(page) = c.page else {
        return false;
    };
    (model.indexes().page_items_by_page().get(&page))
        .filter_map(|id| model.table::<PageItem>().get(id)?.kind.wire_marker())
        .any(|m| {
            m.connections.contains(&wire)
                && (!crossed || crosses(c, m))
                && (!of_cable || is_cable_mark_by(m, |x| cable_in(model, x)))
        })
}

/// Counts, by page, the reported wires (`moved`) that crossed a mark in `base` and cross none in `candidate`, and the
/// cores and cabled bus lines that are new or crossed a mark of their cable, for which rule 4 found none (doc 06 §3.6
/// "What goes with what moves").
pub(crate) fn unmarked(
    base: &ew_model::Model,
    candidate: &ew_model::Model,
    moved: &BTreeSet<Id<Connection>>,
) -> BTreeMap<Id<Page>, usize> {
    let mut counts: BTreeMap<Id<Page>, usize> = BTreeMap::new();
    for &cid in moved {
        let Some(page) = (candidate.table::<Connection>().get(&cid)).and_then(|c| c.page) else {
            continue;
        };
        let lost = has_mark(base, cid, false, true) && !has_mark(candidate, cid, false, true);
        let bare = cable_in(candidate, cid).is_some()
            && !has_mark(candidate, cid, true, true)
            && (base.table::<Connection>().get(&cid).is_none() || has_mark(base, cid, true, true));
        if lost || bare {
            *counts.entry(page).or_default() += 1;
        }
    }
    counts
}

/// The marks follow the connections `connections` whose kind this transaction set (`fields.set` and
/// `fields.set_many`: Connect cores…, the Cable form on a cable that exists, Properties): a connection that left a cable
/// leaves that cable's marks (a wire marker all of whose connections were cores of that cable), and a mark with no
/// connection left goes; a connection that became a cable's core gets the cable's mark on its page, or joins the one
/// there ([`mark_cores`]). A core that moves to another core of the same cable keeps its mark.
pub(crate) fn follow_kinds(tx: &mut TxBuilder<'_>, connections: &[Id<Connection>]) -> Result<(), CmdError> {
    let base_kind = |tx: &TxBuilder<'_>, c: Id<Connection>| {
        tx.base_row(&(ew_schema::Kind::Connection, c.cast()))
            .and_then(|r| r.get::<Connection>().map(|c| c.kind.clone()))
    };
    let mut joined: BTreeMap<Id<Device>, Vec<Id<Connection>>> = BTreeMap::new();
    for c in connections {
        let before = base_kind(tx, *c).and_then(|k| cable_of(tx, &k));
        let now = tx.get::<Connection>(*c).and_then(|x| cable_of(tx, &x.kind));
        if before == now {
            continue;
        }
        if let Some(left) = before {
            for mark in tx.markers_of_connection(*c) {
                let Some(m) = tx
                    .get::<PageItem>(mark)
                    .and_then(|i| i.kind.wire_marker().cloned())
                else {
                    continue;
                };
                let of_cable = m
                    .connections
                    .iter()
                    .all(|x| base_kind(tx, *x).and_then(|k| cable_of(tx, &k)) == Some(left));
                if !of_cable {
                    continue;
                }
                if m.connections.iter().all(|x| x == c) {
                    tx.delete_many(&[(ew_schema::Kind::PageItem, mark.cast())])?;
                } else {
                    tx.update::<PageItem>(mark, |item| {
                        if let PageItemKind::WireMarker(m) = &mut item.kind {
                            m.connections.retain(|x| x != c);
                        }
                    })?;
                }
            }
        }
        if let Some(cable) = now {
            joined.entry(cable).or_default().push(*c);
        }
    }
    for (cable, wires) in joined {
        mark_cores(tx, cable, &wires)?;
    }
    Ok(())
}

/// The place of the mark of bus lines: across the longest segment of the first routed line, in its middle, where
/// the line's tag stood before it had a mark (a bus layout's trunk); `None` without a routed segment. It lists every
/// one of `routes`.
pub(crate) fn bus_placement(routes: &[(Id<Connection>, Vec<Pt2>)]) -> Option<MarkPlace> {
    let (_, pts) = routes.iter().find(|(_, pts)| pts.len() >= 2)?;
    let (a, b) = pts
        .windows(2)
        .map(|w| (w[0], w[1]))
        .filter(|(a, b)| a != b)
        .fold(None::<(Pt2, Pt2)>, |best, (a, b)| {
            let len = |(p, q): (Pt2, Pt2)| (q.x.0 - p.x.0).abs() + (q.y.0 - p.y.0).abs();
            if best.is_none_or(|x| len((a, b)) > len(x)) {
                Some((a, b))
            } else {
                best
            }
        })?;
    let at = Pt2::new(Nm(a.x.0 + (b.x.0 - a.x.0) / 2), Nm(a.y.0 + (b.y.0 - a.y.0) / 2));
    // Across a horizontal run the mark's line stands upright, across an upright run it lies flat.
    let angle = if a.y == b.y { Angle2(90_000) } else { Angle2::ZERO };
    // Every line of the cable on the page is the mark's, the one it stands on first.
    Some((at, angle, routes.iter().map(|(id, _)| *id).collect()))
}

/// How many places of a mark are kept for the drawn page to choose from, and how far apart they lie.
const PLACES: usize = 40;
const APART: i64 = CABLE_MARK_ROOM.0 / 4;

/// A stretch between two consecutive segment ends that a mark's line can cross.
struct Stretch {
    /// How many cores run through it (module documentation), whether no other wire runs along them, whether it has
    /// room, whether the line lies level, and how long it is: the best is the greatest.
    rank: (usize, bool, bool, bool, i64),
    from: i64,
    /// The cores, each by where the line crosses it.
    crossed: Vec<(i64, Id<Connection>)>,
}

impl Stretch {
    /// The mark `by` beside the middle of the stretch.
    fn place(&self, by: i64) -> MarkPlace {
        let along = self.from + self.rank.4 / 2 + by;
        let first = self.crossed.first().map_or(0, |c| c.0);
        let last = self.crossed.last().map_or(0, |c| c.0);
        let centre = first + (last - first) / 2;
        let (at, angle) = if self.rank.3 {
            (Pt2::new(Nm(centre), Nm(along)), Angle2::ZERO)
        } else {
            (Pt2::new(Nm(along), Nm(centre)), Angle2(90_000))
        };
        (at, angle, self.crossed.iter().map(|c| c.1).collect())
    }
}

/// The segments of `routes` that a level or an upright mark's line would cross, each with its connection: (position
/// across the line, from, to along the wire).
fn segments(routes: &[(Id<Connection>, Vec<Pt2>)], level: bool) -> Vec<(Id<Connection>, i64, i64, i64)> {
    let crossed = |(id, pts): &(Id<Connection>, Vec<Pt2>)| {
        let id = *id;
        let of = |w: &[Pt2]| {
            let (a, b) = (w[0], w[1]);
            let (across, from, to) = if level {
                (a.x == b.x).then_some((a.x.0, a.y.0, b.y.0))?
            } else {
                (a.y == b.y).then_some((a.y.0, a.x.0, b.x.0))?
            };
            (from != to).then_some((id, across, from.min(to), from.max(to)))
        };
        pts.windows(2).filter_map(of).collect::<Vec<_>>()
    };
    routes.iter().flat_map(crossed).collect()
}

/// The places of a mark over the routed connections `routes`, of those the page holds (`page`), the best first (module
/// documentation): its point, its angle (0: a horizontal line across vertical wires; 90000: a vertical line across
/// horizontal ones) and the connections it crosses in the line's order; none when no connection has a segment for the
/// line to cross. After the first, the middles of the other stretches that the same cores run through, then the places
/// beside all these middles, the nearest first, at most [`PLACES`] in all.
pub(crate) fn placements(
    routes: &[(Id<Connection>, Vec<Pt2>)],
    page: &[(Id<Connection>, Vec<Pt2>)],
) -> Vec<MarkPlace> {
    let mut stretches: Vec<Stretch> = Vec::new();
    for horizontal_line in [true, false] {
        let own = segments(routes, horizontal_line);
        // The wires that run along a core on its line, for some of its way.
        let along: Vec<_> = (segments(page, horizontal_line).into_iter())
            .filter(|o| {
                own.iter()
                    .any(|s| s.0 != o.0 && s.1 == o.1 && s.2 < o.3 && o.2 < s.3)
            })
            .collect();
        let mut ends: Vec<i64> = own.iter().chain(&along).flat_map(|s| [s.2, s.3]).collect();
        ends.sort_unstable();
        ends.dedup();
        for w in ends.windows(2) {
            let (lo, hi) = (w[0], w[1]);
            // The connections running through the whole stretch, each once, by where the line crosses them, one at a
            // point.
            let mut crossed: Vec<(i64, Id<Connection>)> = Vec::new();
            for (id, across, from, to) in &own {
                if *from <= lo && hi <= *to && !crossed.iter().any(|(at, c)| c == id || at == across) {
                    crossed.push((*across, *id));
                }
            }
            if crossed.is_empty() {
                continue;
            }
            crossed.sort();
            let alone = !along.iter().any(|(id, across, from, to)| {
                *from <= lo && hi <= *to && crossed.iter().any(|(at, c)| at == across && c != id)
            });
            let roomy = hi - lo >= CABLE_MARK_ROOM.0;
            stretches.push(Stretch {
                rank: (
                    crossed.len() - usize::from(!roomy && crossed.len() > 2),
                    alone,
                    roomy,
                    horizontal_line,
                    hi - lo,
                ),
                from: lo,
                crossed,
            });
        }
    }
    // (A stable sort: of equal ones the first.)
    stretches.sort_by_key(|s| std::cmp::Reverse(s.rank));
    let cores = |s: &Stretch| (s.rank.1, s.crossed.iter().map(|c| c.1).collect::<BTreeSet<_>>());
    let Some(best) = stretches.first().map(cores) else {
        return Vec::new();
    };
    stretches.retain(|s| cores(s) == best);
    let longest = stretches.iter().map(|s| s.rank.4).max().unwrap_or(0);
    // A place lies [`APART`] from the ends of its stretch, but for its middle.
    let beside = |n: i64| {
        let near = move |s: &&Stretch| n == 0 || n * APART <= s.rank.4 / 2 - APART;
        let sides: &[i64] = if n == 0 { &[0] } else { &[-1, 1] };
        (stretches.iter().filter(near))
            .flat_map(move |s| sides.iter().map(move |side| s.place(side * n * APART)))
    };
    (0..=longest / APART).flat_map(beside).take(PLACES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i64, y: i64) -> Pt2 {
        Pt2::new(Nm(x * 1_000_000), Nm(y * 1_000_000))
    }

    /// Three supply wires that come in from the left and turn down side by side: the line crosses the vertical runs
    /// where all three run, horizontally, in the middle of that stretch, left to right.
    #[test]
    fn three_wires_turning_down_get_a_horizontal_line_where_all_run() {
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let (a, b, c) = (id(1), id(2), id(3));
        let routes = vec![
            (a, vec![p(16, 12), p(88, 12), p(88, 36)]),
            (b, vec![p(16, 16), p(80, 16), p(80, 36)]),
            (c, vec![p(16, 20), p(72, 20), p(72, 36)]),
        ];
        let (at, angle, order) = placements(&routes, &routes).swap_remove(0);
        // Horizontally the three run side by side from 16 to 72 mm (56 mm), vertically from 20 to 36 mm (16 mm):
        // both roomy, the horizontal line wins.
        assert_eq!(angle, Angle2::ZERO);
        assert_eq!(at, p(80, 28));
        assert_eq!(order, [c, b, a]);
    }

    /// The core and the shield of one pin leave it along one line: a mark names one of them there and goes across the other
    /// where it runs alone, so no name prints over another.
    #[test]
    fn two_cores_on_one_line_are_marked_apart() {
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let (core, shield) = (id(1), id(2));
        let routes = vec![
            (core, vec![p(20, 40), p(20, 10)]),
            (shield, vec![p(20, 40), p(20, 30), p(60, 30)]),
        ];
        let first = placements(&routes, &routes).swap_remove(0);
        assert_eq!(first.2.len(), 1, "{first:?}");
        let rest: Vec<_> = routes
            .iter()
            .filter(|r| !first.2.contains(&r.0))
            .cloned()
            .collect();
        let second = placements(&rest, &routes).swap_remove(0);
        for (at, angle, _) in [&first, &second] {
            let level = *angle == Angle2::ZERO;
            let on =
                |r: &&(Id<Connection>, Vec<Pt2>)| ew_drafting::marks::crossing(&r.1, *at, level).is_some();
            assert_eq!(routes.iter().filter(on).count(), 1, "{at:?}");
        }
    }

    /// Three cores that run together only for less than a mark needs: the mark crosses the two that run on beside each
    /// other with room, and the third gets its own.
    #[test]
    fn a_mark_leaves_a_core_out_for_room() {
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let (a, b, c) = (id(1), id(2), id(3));
        let routes = vec![
            (a, vec![p(20, 10), p(20, 60)]),
            (b, vec![p(30, 10), p(30, 60)]),
            (c, vec![p(40, 57), p(40, 60)]),
        ];
        let (at, _, cores) = placements(&routes, &routes).swap_remove(0);
        assert_eq!(cores, [a, b]);
        assert_eq!(at, Pt2::new(Nm(25_000_000), Nm(33_500_000)));
    }

    /// Wires that only run horizontally get a vertical line; a wire without a route is left out; nothing to cross
    /// gives no mark.
    #[test]
    fn horizontal_wires_get_a_vertical_line_and_unrouted_ones_none() {
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let (a, b, c) = (id(1), id(2), id(3));
        let routes = vec![
            (a, vec![p(10, 40), p(50, 40)]),
            (b, vec![p(10, 44), p(50, 44)]),
            (c, Vec::new()),
        ];
        let (at, angle, order) = placements(&routes, &routes).swap_remove(0);
        assert_eq!(angle, Angle2(90_000));
        assert_eq!(at, p(30, 42));
        assert_eq!(order, [a, b]);
        assert_eq!(placements(&[(c, Vec::new())], &[]), []);
    }
}
