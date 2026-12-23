// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The wires layer of a page (see the module documentation of `page`): the connections, the junctions, the
//! bridges and the level ties, and the lines a wire marker crosses.

#[allow(clippy::wildcard_imports)]
use super::*;

impl Builder<'_> {
    pub(super) fn wires(&mut self, view: &PageView) {
        let cps = cp_map(view);
        let page = page_rect(view);
        let stroke = wire_stroke(view.grid);
        // The drawn polylines in connection-ID order (the hop rule of `crate::hops` reads them all first), each with
        // its stroke: a joint is one thick line, whatever kind of line it was drawn as, and a fluid pilot or drain
        // line is dashed 4:2 in the page's wire pen. An unrouted
        // connection is the dashed right-angled line between its ends in the thinnest pen, and no wire: it
        // takes and makes no hop.
        let mut drawn: Vec<(Id<Connection>, Vec<Pt2>)> = Vec::new();
        let mut strokes: Vec<Stroke> = Vec::new();
        // A flexible fluid line (a hose, ISO 1219-1) is drawn as an arc between its ends.
        let mut flexible: Vec<bool> = Vec::new();
        let mut unrouted: Vec<(Id<Connection>, Vec<Pt2>)> = Vec::new();
        for cv in sorted_connections(view) {
            let c = &cv.connection;
            let Some(pts) = polyline_of(view, &cps, c, page) else {
                self.out
                    .findings
                    .push(PageFinding::UnresolvedEnd { connection: c.id });
                continue;
            };
            if pts.len() < 2 {
                continue;
            }
            if c.route.is_empty() {
                unrouted.push((c.id, pts));
                continue;
            }
            drawn.push((c.id, pts));
            let hose = matches!(&c.kind, ConnectionKind::Fluid(f) if f.line_kind == LineKind::Flexible);
            flexible.push(hose && !cv.joint);
            strokes.push(match &c.kind {
                _ if cv.joint => Stroke::solid(JOINT_WIDTH),
                ConnectionKind::Fluid(f) if matches!(f.line_kind, LineKind::Pilot | LineKind::Drain) => {
                    stroke.clone().dashed(DashPattern::Dash42)
                }
                _ => stroke.clone(),
            });
        }
        // The wires of one pin that share their run out of it part with a bevel (docs/design/06a-drafting.md §3.4).
        let mut lines: Vec<Vec<Pt2>> = drawn.iter().map(|(_, p)| p.clone()).collect();
        let mut at_pin: BTreeMap<(Uuid, u16), Vec<usize>> = BTreeMap::new();
        for (k, (id, _)) in drawn.iter().enumerate() {
            if let Some(cv) = view.connections.iter().find(|c| c.connection.id == *id) {
                for e in [&cv.connection.a, &cv.connection.b] {
                    if let Endpoint::Cp(f, idx) = e {
                        at_pin.entry((f.as_uuid(), *idx)).or_default().push(k);
                    }
                }
            }
        }
        let pins: Vec<(Pt2, Vec<usize>)> = at_pin
            .into_iter()
            .filter_map(|(key, ks)| Some((cps.get(&key)?.0, ks)))
            .collect();
        let step = Nm(view.grid.at(1).map_or(0, |n| n.0) - view.grid.at(0).map_or(0, |n| n.0));
        crate::route::bevel_partings(&mut lines, &pins, step);
        trim_bevel_junctions(view, &drawn, &mut lines);
        // Crossings as hops are found on the lines as drawn, their partings bevelled.
        let hopped = match view.crossings {
            Crossings::Plain => Vec::new(),
            Crossings::Hops => hops(&lines),
        };
        // A text a line runs through stays readable: the line is cut round it.
        let cut = |path: Path| crate::knockout::knock_out(&path, &view.knockouts).unwrap_or(path);
        for (k, (id, _)) in drawn.iter().enumerate() {
            let pts = &lines[k];
            if pts.len() < 2 {
                continue;
            }
            let path = match hopped.get(k) {
                _ if flexible[k] => flexible_arc(pts),
                Some(h) if !h.is_empty() => hop_path(pts, h),
                _ => Path::polyline(pts),
            };
            self.push(
                Item::path(cut(path), Some(strokes[k].clone()), None).with_entity(EntityRef(id.as_uuid())),
            );
        }
        for (id, pts) in &unrouted {
            let dashed = Stroke::pen(Pen::P013).dashed(DashPattern::Dash42);
            self.push(
                Item::path(cut(Path::polyline(pts)), Some(dashed), None).with_entity(EntityRef(id.as_uuid())),
            );
        }
        let mut junctions: Vec<&JunctionView> = view.junctions.iter().collect();
        junctions.sort_by_key(|j| j.junction.id);
        for jv in junctions {
            let j = &jv.junction;
            let entity = EntityRef(j.id.as_uuid());
            let orient = match &j.style {
                JunctionStyle::Bevel(b) => b.orient,
                _ => Orient2::R0,
            };
            match &jv.symbol {
                Some(s) => {
                    let key = self.geometry(s, orient);
                    self.push(Item::instance(key, Transform::from_translation(j.at)).with_entity(entity));
                }
                None if matches!(j.style, JunctionStyle::Dot) => self.push(
                    Item::path(Path::circle(j.at, JUNCTION_DOT_RADIUS), None, Some(Brush::BLACK))
                        .with_entity(entity),
                ),
                None => {}
            }
        }
        self.bridges(view, &lines);
    }

    /// The bridges of the page's strips (module documentation, "Bridges"), over the page's drawn wires `lines`.
    fn bridges(&mut self, view: &PageView, lines: &[Vec<Pt2>]) {
        let stroke = wire_stroke(view.grid);
        // Every drawn lead whose centre lies on its line, a terminal's alone or in a strip segment and a symbol's
        // drawn alone: (its centre, its pin's point, whether it leaves up or down).
        let cps = page_drawn_cps(view);
        let reps: BTreeMap<Uuid, &RepView> = view.reps.iter().map(|r| (r.rep.id.as_uuid(), r)).collect();
        let mut leads: Vec<(Pt2, Pt2, bool)> = cps
            .iter()
            .filter_map(|((function, _), (at, dir, rep))| {
                let upright = match dir {
                    Dir4::Up | Dir4::Down => true,
                    Dir4::Left | Dir4::Right => false,
                    Dir4::Unknown(_) => return None,
                };
                let c = lead_centre(&cps, reps.get(rep)?, *function)?;
                let on_line = if upright {
                    c.x == at.x && c.y != at.y
                } else {
                    c.y == at.y && c.x != at.x
                };
                on_line.then_some((c, *at, upright))
            })
            .collect();
        // And every straight segment of a drawn wire: a bar that stands past a short lead's clamp crosses its wire.
        for line in lines {
            for w in line.windows(2) {
                if w[0] != w[1] && (w[0].x == w[1].x || w[0].y == w[1].y) {
                    leads.push((w[0], w[1], w[0].x == w[1].x));
                }
            }
        }
        for (leave, points) in Self::bridge_rows(view) {
            let (Some(first), Some(last)) = (points.first().map(|p| p.at), points.last().map(|p| p.at))
            else {
                continue;
            };
            let upright = matches!(leave, Dir4::Up | Dir4::Down);
            // A point's place along the bar and across it.
            let along = |p: Pt2| if upright { p.x.0 } else { p.y.0 };
            let across = |p: Pt2| if upright { p.y.0 } else { p.x.0 };
            let (lo, hi, bar) = (along(first), along(last), across(first));
            // A lead or a wire the bridge does not join, crossed between its points, is hopped over.
            let mut hops: Vec<i64> = leads
                .iter()
                .filter(|(c, at, u)| {
                    *u == upright
                        && lo < along(*at)
                        && along(*at) < hi
                        && across(*c).min(across(*at)) < bar
                        && bar < across(*c).max(across(*at))
                        && !points.iter().any(|p| along(p.at) == along(*at))
                })
                .map(|(_, at, _)| along(*at))
                .collect();
            hops.sort_unstable();
            hops.dedup();
            // The crossings' hop (doc 06), towards the clamps the row's leads leave to: away from a terminal's circle.
            let below = matches!(leave, Dir4::Down | Dir4::Right);
            let r = crate::hops::HOP_RADIUS;
            let path = if hops.is_empty() {
                Path::line(first, last)
            } else if upright {
                crate::hops::hop_path_with(&[first, last], &[(0, hops)], r, below)
            } else {
                // A bar down a column of leads: the hop drawn across x and y swapped, and swapped back.
                let swap = |p: Pt2| Pt2::new(p.y, p.x);
                let path = crate::hops::hop_path_with(&[swap(first), swap(last)], &[(0, hops)], r, below);
                Path {
                    els: path.els.into_iter().map(|e| e.map(swap)).collect(),
                }
            };
            self.push(Item::path(path, Some(stroke.clone()), None));
            // A point past its clamp (a lane beyond a short lead) whose clamp no wire leaves is joined to it by the
            // lead's line drawn on, so its dot never stands apart from the terminal it joins.
            for p in &points {
                let past = if below {
                    across(p.at) > across(p.clamp)
                } else {
                    across(p.at) < across(p.clamp)
                };
                if past
                    && !lines
                        .iter()
                        .any(|l| l.first() == Some(&p.clamp) || l.last() == Some(&p.clamp))
                {
                    self.push(Item::path(Path::line(p.clamp, p.at), Some(stroke.clone()), None));
                }
            }
            for p in points {
                self.push(Item::path(
                    Path::circle(p.at, JUNCTION_DOT_RADIUS),
                    None,
                    Some(Brush::BLACK),
                ));
            }
        }
        let tie = Stroke::pen(Pen::P013).dashed(DashPattern::Dash42);
        for (a, b) in Self::level_ties(view) {
            self.push(Item::path(Path::line(a, b), Some(tie.clone()), None));
        }
    }

    /// The ties of the page's blocks (module documentation, "Level ties"): per pair of neighbouring symbols of one
    /// function, one of them drawn through a pin map (a block's level from 2), that stand on one height at most three
    /// grid steps apart, the dashed line between their bodies half a grid step above their middle, [`LEVEL_TIE_GAP`]
    /// clear of each body.
    pub(crate) fn level_ties(view: &PageView) -> Vec<(Pt2, Pt2)> {
        let most = view.grid.at(3).unwrap_or(Nm(15_000_000));
        let mut by_function: BTreeMap<Uuid, Vec<&RepView>> = BTreeMap::new();
        for rv in &view.reps {
            if let [f] = rv.rep.functions.as_slice()
                && rv.terminals.is_empty()
                && rv.symbol.is_some()
            {
                by_function.entry(f.as_uuid()).or_default().push(rv);
            }
        }
        let mut out = Vec::new();
        for (_, mut reps) in by_function {
            if reps.len() < 2 || reps.iter().all(|r| r.rep.pin_map.is_empty()) {
                continue;
            }
            reps.sort_by_key(|r| (r.rep.pos.y, r.rep.pos.x, r.rep.id));
            for w in reps.windows(2) {
                let (a, b) = (&w[0].rep, &w[1].rep);
                let (Some(da), Some(db)) = (&w[0].symbol, &w[1].symbol) else {
                    continue;
                };
                if a.pos.y != b.pos.y || b.pos.x - a.pos.x > most {
                    continue;
                }
                // The bodies: the extent of the symbols' drawn graphics (their texts are left out).
                let drawn = |def: &SymbolDef, orient| {
                    symbol::lower(def, orient)
                        .graphics
                        .items
                        .iter()
                        .filter_map(|i| match &i.kind {
                            ItemKind::Path(p) => p.path.bounds(),
                            _ => None,
                        })
                        .reduce(Rect::union)
                };
                let (Some(ga), Some(gb)) = (drawn(da, a.orient), drawn(db, b.orient)) else {
                    continue;
                };
                let x0 = a.pos.x + ga.max().x + LEVEL_TIE_GAP;
                let x1 = b.pos.x + gb.min().x - LEVEL_TIE_GAP;
                // Half a grid step above the bodies' middle: clear of the numbers printed beside the bodies and of a
                // bridge across the lower leads.
                let y = a.pos.y - Nm(view.grid.at(1).unwrap_or(Nm(2_000_000)).0 / 2);
                if x0 < x1 {
                    out.push((Pt2::new(x0, y), Pt2::new(x1, y)));
                }
            }
        }
        out
    }

    /// The lines of the page's bridges (module documentation, "Bridges"): per bridge in the view's order, per row of
    /// its terminals, the way the row's leads leave and the points it joins along the line, at least two; the line
    /// runs from the first to the last. Each line stands in its lane across the leads ([`bridge_lanes`]).
    pub(crate) fn bridge_rows(view: &PageView) -> Vec<(Dir4, Vec<BridgePoint>)> {
        let cps = page_drawn_cps(view);
        let reps: BTreeMap<Uuid, &RepView> = view.reps.iter().map(|r| (r.rep.id.as_uuid(), r)).collect();
        // Each row: the way its leads leave, its place across them (half way along a lead), its first lane, its
        // points at that place.
        let mut rows: Vec<(Dir4, i64, u32, Vec<BridgePoint>)> = Vec::new();
        for bridge in &view.bridges {
            // Each terminal's point half way along its bridged lead, by the way the lead leaves, the line across it
            // and its level: a block's level from 2 (a symbol drawn through a pin map) starts a lane further out.
            let mut by_line: BTreeMap<(u8, i64, u32), (Dir4, Vec<BridgePoint>)> = BTreeMap::new();
            for (function, idx) in &bridge.clamps {
                let Some((at, dir, rep)) = cps.get(&(function.as_uuid(), *idx)) else {
                    continue;
                };
                let Some(rv) = reps.get(rep) else {
                    continue;
                };
                let Some(c) = lead_centre(&cps, rv, function.as_uuid()) else {
                    continue;
                };
                // A block's level from 2 is drawn through a pin map onto CPs its symbol does not name; a pin map that
                // only exchanges the symbol's own clamps (a terminal turned to its first wire) is level 1.
                let first_lane = u32::from(rv.rep.pin_map.iter().any(|e| {
                    rv.symbol
                        .as_ref()
                        .is_some_and(|def| !def.cps.iter().any(|c| c.fn_cp == e.idx))
                }));
                let mid = Pt2::new(
                    Nm(c.x.0 + (at.x.0 - c.x.0).div_euclid(2)),
                    Nm(c.y.0 + (at.y.0 - c.y.0).div_euclid(2)),
                );
                let key = match dir {
                    Dir4::Up => (0, mid.y.0, first_lane),
                    Dir4::Down => (1, mid.y.0, first_lane),
                    Dir4::Left => (2, mid.x.0, first_lane),
                    Dir4::Right => (3, mid.x.0, first_lane),
                    Dir4::Unknown(_) => continue,
                };
                by_line
                    .entry(key)
                    .or_insert_with(|| (dir.clone(), Vec::new()))
                    .1
                    .push(BridgePoint { at: mid, clamp: *at });
            }
            for ((side, across, first_lane), (leave, mut points)) in by_line {
                points.sort_by_key(|p| if side < 2 { p.at.x } else { p.at.y });
                points.dedup_by_key(|p| p.at);
                if points.len() >= 2 {
                    rows.push((leave, across, first_lane, points));
                }
            }
        }
        let lanes = bridge_lanes(&rows);
        // A lane is a hop, a dot's width and a line's width further towards the clamps than the one before it.
        let pitch = crate::hops::HOP_RADIUS + 2 * JUNCTION_DOT_RADIUS.0 + wire_stroke(view.grid).width.0;
        rows.into_iter()
            .zip(lanes)
            .map(|((leave, _, _, points), lane)| {
                let out = pitch * i64::from(lane);
                let (dx, dy) = match leave {
                    Dir4::Up => (0, -out),
                    Dir4::Down => (0, out),
                    Dir4::Left => (-out, 0),
                    _ => (out, 0),
                };
                let points = points
                    .into_iter()
                    .map(|p| BridgePoint {
                        at: Pt2::new(p.at.x + Nm(dx), p.at.y + Nm(dy)),
                        ..p
                    })
                    .collect();
                (leave, points)
            })
            .collect()
    }

    /// The crossings of the connections `ids` drawn on the page with the line through `at` (horizontal or
    /// vertical), along the line ([`ew_drafting::marks::crossing`]); a connection the page does not draw, or one the line misses,
    /// has none.
    pub(crate) fn marker_crossings(
        view: &PageView,
        ids: &[Id<Connection>],
        at: Pt2,
        horizontal: bool,
    ) -> Vec<Nm> {
        let cps = cp_map(view);
        let page = page_rect(view);
        ids.iter()
            .filter_map(|id| view.connections.iter().find(|c| c.connection.id == *id))
            .filter_map(|cv| polyline_of(view, &cps, &cv.connection, page))
            .filter_map(|pts| ew_drafting::marks::crossing(&pts, at, horizontal))
            .collect()
    }
}

/// A point of a bridge's line ([`Builder::bridge_rows`]) and the clamp of the terminal it joins there.
#[derive(Clone, Copy)]
pub(crate) struct BridgePoint {
    pub at: Pt2,
    clamp: Pt2,
}

/// The lane of each bridge row (module documentation, "Bridges"): rows whose leads leave the same way at one place
/// across them share a line, and of those, rows whose spans along it overlap (or meet) never share a lane. In the
/// order of their first lane, then of their first point along the line, then of their last, each row takes the
/// lowest lane from its first (0 for a level-1 row, 1 for a block's level from 2) that no row before it that it
/// overlaps holds. A row alone on its line keeps its first lane.
fn bridge_lanes(rows: &[(Dir4, i64, u32, Vec<BridgePoint>)]) -> Vec<u32> {
    let side = |d: &Dir4| match d {
        Dir4::Up => 0u8,
        Dir4::Down => 1,
        Dir4::Left => 2,
        _ => 3,
    };
    let span = |r: &(Dir4, i64, u32, Vec<BridgePoint>)| {
        let along = |p: &BridgePoint| if side(&r.0) < 2 { p.at.x.0 } else { p.at.y.0 };
        let first = r.3.first().map_or(0, along);
        let last = r.3.last().map_or(0, along);
        (first.min(last), first.max(last))
    };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&i| (side(&rows[i].0), rows[i].1, rows[i].2, span(&rows[i]), i));
    let mut lanes = vec![0u32; rows.len()];
    for (k, &i) in order.iter().enumerate() {
        let (lo, hi) = span(&rows[i]);
        let taken: Vec<u32> = order[..k]
            .iter()
            .filter(|&&j| side(&rows[j].0) == side(&rows[i].0) && rows[j].1 == rows[i].1)
            .filter(|&&j| {
                let (a, b) = span(&rows[j]);
                a <= hi && lo <= b
            })
            .map(|&j| lanes[j])
            .collect();
        let mut lane = rows[i].2;
        while taken.contains(&lane) {
            lane += 1;
        }
        lanes[i] = lane;
    }
    lanes
}

/// The centre of the lead of `function` that `rv` draws: the insertion point of a symbol drawn alone; in a strip
/// segment, half way between the terminal's side-1 and side-2 points. `None` for a function the segment does not draw.
fn lead_centre(cps: &BTreeMap<(Uuid, u16), (Pt2, Dir4, Uuid)>, rv: &RepView, function: Uuid) -> Option<Pt2> {
    if rv.terminals.is_empty() {
        return Some(rv.rep.pos);
    }
    let t = rv.terminals.iter().find(|t| t.function.as_uuid() == function)?;
    let side = |idxs: &[u16]| {
        idxs.iter()
            .find_map(|i| cps.get(&(function, *i)))
            .map(|(p, _, _)| *p)
    };
    let (a, b) = (side(&t.side1)?, side(&t.side2)?);
    Some(Pt2::new(
        Nm(a.x.0 + (b.x.0 - a.x.0).div_euclid(2)),
        Nm(a.y.0 + (b.y.0 - a.y.0).div_euclid(2)),
    ))
}

/// The arc of a flexible fluid line through the ends of its route `pts` (ISO 1219-1, a hose): a quadratic curve whose
/// control point stands a quarter of the chord off the chord's middle, to the left of the direction from the first
/// end to the last; the straight line where both ends coincide.
fn flexible_arc(pts: &[Pt2]) -> Path {
    let (Some(a), Some(b)) = (pts.first(), pts.last()) else {
        return Path::polyline(pts);
    };
    let (dx, dy) = (i128::from(b.x.0 - a.x.0), i128::from(b.y.0 - a.y.0));
    if dx == 0 && dy == 0 {
        return Path::polyline(pts);
    }
    // The middle of the chord, moved by a quarter of the chord turned a quarter left: (-dy, dx) / 4.
    let mid = |p: i64, q: i64| (i128::from(p) + i128::from(q)) / 2;
    let sat = |v: i128| Nm(i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX }));
    let control = Pt2::new(sat(mid(a.x.0, b.x.0) - dy / 4), sat(mid(a.y.0, b.y.0) + dx / 4));
    Path::builder().move_to(*a).quad_to(control, *b).build()
}

/// One cardinal arm of a bevel junction: `(unit_direction, arm_length)`.
type BevelArm = ((i64, i64), i64);

/// The two cardinal arm vectors of a bevel junction symbol in `orient`.
fn bevel_arms(def: &SymbolDef, orient: Orient2) -> Option<(BevelArm, BevelArm)> {
    let (a, b) = def.graphics.iter().find_map(|p| match p {
        ew_schema::Primitive::Line(l) => Some((l.from, l.to)),
        ew_schema::Primitive::Polyline(pl) if pl.points.len() == 2 => Some((pl.points[0], pl.points[1])),
        _ => None,
    })?;
    let arm = |pt: Pt2| -> Option<((i64, i64), i64)> {
        let p = orient.apply(pt);
        let (dx, dy) = (p.x.0, p.y.0);
        if (dx == 0) == (dy == 0) {
            return None;
        }
        Some(((dx.signum(), dy.signum()), dx.abs() + dy.abs()))
    };
    let (a1, a2) = (arm(a)?, arm(b)?);
    if a1.0.0 * a2.0.0 + a1.0.1 * a2.0.1 != 0 {
        return None;
    }
    Some((a1, a2))
}

/// Trims wire segments entering each `JunctionStyle::Bevel` junction back by the bevel arm length along the bevel's
/// axes so the straight line breaks cleanly into the 45° bevel without protruding through `j.at`. When a third arm
/// enters opposite one bevel axis (a T-junction), only that bevel axis is trimmed so the perpendicular drop still
/// meets the opposite arm cleanly at `j.at`; when neither opposite arm is present (a 2-arm corner), both bevel axes
/// are trimmed.
fn trim_bevel_junctions(view: &PageView, drawn: &[(Id<Connection>, Vec<Pt2>)], lines: &mut [Vec<Pt2>]) {
    let mut conns: BTreeMap<Id<Connection>, &Connection> = BTreeMap::new();
    for cv in &view.connections {
        conns.insert(cv.connection.id, &cv.connection);
    }
    let ortho_dir = |from: Pt2, to: Pt2| -> Option<((i64, i64), i64)> {
        let (dx, dy) = (to.x.0 - from.x.0, to.y.0 - from.y.0);
        if (dx == 0) == (dy == 0) {
            return None;
        }
        Some(((dx.signum(), dy.signum()), dx.abs() + dy.abs()))
    };
    for jv in &view.junctions {
        let j = &jv.junction;
        let JunctionStyle::Bevel(b) = &j.style else {
            continue;
        };
        let Some(sym) = &jv.symbol else {
            continue;
        };
        let Some(((d1, len1), (d2, len2))) = bevel_arms(&sym.def, b.orient) else {
            continue;
        };
        // Each drawn wire arm meeting this junction at `j.at`: (line_idx, at_start, dir, seg_len).
        let mut arms: Vec<(usize, bool, (i64, i64), i64)> = Vec::new();
        for (k, (cid, _)) in drawn.iter().enumerate() {
            let Some(c) = conns.get(cid) else { continue };
            let pts = &lines[k];
            if pts.len() < 2 {
                continue;
            }
            if c.a == Endpoint::Junction(j.id)
                && pts[0] == j.at
                && let Some((dir, seg_len)) = ortho_dir(pts[0], pts[1])
            {
                arms.push((k, true, dir, seg_len));
            }
            if c.b == Endpoint::Junction(j.id)
                && pts[pts.len() - 1] == j.at
                && let Some((dir, seg_len)) = ortho_dir(pts[pts.len() - 1], pts[pts.len() - 2])
            {
                arms.push((k, false, dir, seg_len));
            }
        }
        let opp1 = (-d1.0, -d1.1);
        let opp2 = (-d2.0, -d2.1);
        let has_opp_1 = arms.iter().any(|(_, _, dir, _)| *dir == opp1);
        let has_opp_2 = arms.iter().any(|(_, _, dir, _)| *dir == opp2);
        let trim_1 = !has_opp_2;
        let trim_2 = !has_opp_1;
        for (k, at_start, dir, seg_len) in arms {
            let len = if trim_1 && dir == d1 && seg_len >= len1 {
                len1
            } else if trim_2 && dir == d2 && seg_len >= len2 {
                len2
            } else {
                continue;
            };
            let trimmed = Pt2::new(j.at.x + Nm(dir.0 * len), j.at.y + Nm(dir.1 * len));
            let line = &mut lines[k];
            if at_start {
                line[0] = trimmed;
            } else {
                let last = line.len() - 1;
                line[last] = trimmed;
            }
            line.dedup();
        }
    }
}
