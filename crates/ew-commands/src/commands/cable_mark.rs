// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable's mark placed with its cores: when drawn wires become a cable's cores in one command (`cable.create`
//! and `conductor.add` with `wires`, the Cable form), each page they lie on gets the cable's mark at once, a wire
//! marker listing them that the page draws as the cable's mark (`ew-scene`, "Cable marks"). A bus line that a cable
//! carries (`bus.cable.set`) gets the mark the same way, listed as a core is, placed across the middle of the
//! line's longest run ([`bus_placement`]).
//!
//! - **A page with a mark of the cable** already (a marker listing one of its cores) takes the new cores that mark's line
//!   crosses into its list, and those without a route; a core some marker lists already stays where it is.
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
//! - **After a move to another page** ([`follow_moves`]) the marks follow the cores: each page that carries a core the
//!   move took there or cut marks it, by the same rule, and the drawn page chooses among the mark's places (doc 06a
//!   §6.1).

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
            && tx.markers_of_connection(*w).is_empty()
        {
            by_page.entry(page).or_default().push(*w);
        }
    }
    let own: BTreeSet<Id<Conductor>> = tx.conductors_of_cable(cable).into_iter().collect();
    for (page, cores) in by_page {
        let marks: Vec<(Id<PageItem>, WireMarker)> = (tx.page_items_on_page(page).into_iter())
            .filter_map(|i| Some((i, tx.get::<PageItem>(i)?.kind.wire_marker()?.clone())))
            .filter(|(_, m)| {
                m.connections.iter().any(|c| {
                    tx.get::<Connection>(*c).is_some_and(|c| match &c.kind {
                        ConnectionKind::Core(k) => own.contains(k),
                        ConnectionKind::Bus(line) => line.cable == Some(cable),
                        _ => false,
                    })
                })
            })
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

/// Whether `m` is a cable's mark: every connection it lists is a core or a bus line of one cable
/// (`ew_derive::cable_mark`).
pub(crate) fn is_cable_mark(tx: &TxBuilder<'_>, m: &WireMarker) -> bool {
    let mut cable = None;
    for c in &m.connections {
        let Some(of) = tx.get::<Connection>(*c).and_then(|c| cable_of(tx, &c.kind)) else {
            return false;
        };
        if *cable.get_or_insert(of) != of {
            return false;
        }
    }
    cable.is_some()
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

/// Updates wire markers for the connections `wires` that moved whole to page `to` by `delta`:
/// - a person's wire annotation all of whose wires now lie on `to` ([`annotation_follows`]) moves to `to` by `delta`
///   and joins [`TxBuilder::annotation_moved`] to choose its place on the drawn page;
/// - every other marker on an old page (a cable's mark, or a partial annotation) lets go of `wires`
///   ([`TxBuilder::unlink_markers`]), and each moved wire joins [`TxBuilder::wire_moved`] so its cable's mark follows
///   it ([`follow_moves`]).
pub(crate) fn follow_moved_wires(
    tx: &mut TxBuilder<'_>,
    wires: &[Id<Connection>],
    to: Id<Page>,
    delta: Pt2,
) -> Result<(), CmdError> {
    let mut markers: BTreeSet<Id<PageItem>> = BTreeSet::new();
    for &cid in wires {
        markers.extend(tx.markers_of_connection(cid));
    }
    for id in markers {
        let Some(item) = tx.get::<PageItem>(id).filter(|i| i.page != to) else {
            continue;
        };
        let PageItemKind::WireMarker(m) = &item.kind else {
            continue;
        };
        if annotation_follows(m, is_cable_mark(tx, m), |c| {
            tx.get::<Connection>(c).is_some_and(|c| c.page == Some(to))
        }) {
            tx.update::<PageItem>(id, |item| {
                item.page = to;
                if let Some(moved) = crate::commands::items::translate_item(item, delta) {
                    *item = moved;
                }
            })?;
            tx.annotation_moved(id);
        }
    }
    for &cid in wires {
        tx.wire_moved(cid);
        tx.unlink_markers(cid, None, Some(to));
    }
    Ok(())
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

/// The marks follow the cores and annotations the moves of the transaction took to another page or cut
/// ([`TxBuilder::wire_moved`], [`TxBuilder::annotation_moved`]): on the page where it is now each core is named by a
/// mark of its cable ([`mark_cores`]), and each moved wire annotation gets its places ([`annotation_places`]). The
/// marks made or moved, each with the places it may take.
pub(crate) fn follow_moves(tx: &mut TxBuilder<'_>) -> Result<Vec<MarkPlaces>, CmdError> {
    let mut moved: BTreeMap<Id<Device>, Vec<Id<Connection>>> = BTreeMap::new();
    for id in tx.take_moved_wires() {
        let Some(c) = tx.get::<Connection>(id) else {
            continue;
        };
        let Some(cable) = cable_of(tx, &c.kind) else {
            continue;
        };
        moved.entry(cable).or_default().push(id);
    }
    let mut made = Vec::new();
    for (cable, wires) in moved {
        made.extend(mark_cores(tx, cable, &wires)?);
    }
    for id in tx.take_moved_annotations() {
        if let Some(places) = annotation_places(tx, id)? {
            made.push(places);
        }
    }
    Ok(made)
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
