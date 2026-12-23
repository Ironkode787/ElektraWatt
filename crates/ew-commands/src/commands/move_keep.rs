// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cross-page move's pairs of interruption points (doc 06 §3.4): `rep.move` with a target page and `keep` keeps
//! each wire whose other end stays behind as a pair of interruption points. [`plan`] says which wires are cut and
//! which junctions go with the moved symbols, before anything is written; [`cut`] makes one pair once the symbols
//! and the junctions have moved.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::Ident;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Endpoint, Extra, FluidLine, Function, FunctionKind, IpDirection, Junction,
    LengthSource, NumberSpec, Page, Representation, SymbolDef, WireOverrides,
};
use ew_units::{Grid, Nm, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::move_places::{Around, Place};
use crate::error::CmdError;
use crate::geometry::{end_point, nearest_grid_point, on_grid};
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use ew_l10n::Text;

/// The interruption points of a cross-page move (`rep.move`'s `keep`): the two forms of EW's interruption-point
/// symbol and the library documents they need.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeepAsIps {
    /// The source form, drawn on the page left.
    #[schemars(with = "UuidS")]
    pub source: Id<SymbolDef>,
    /// The target form, drawn on the page arrived on.
    #[schemars(with = "UuidS")]
    pub target: Id<SymbolDef>,
    /// The library documents of the two forms and their FnDef (`lib/` JSON form), embedded when the move cuts a
    /// wire; empty when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// Whether the target points are planned as on an empty page: what `Session::landing` asks before the symbols have
    /// their place there. Never part of a command that is run.
    #[serde(skip)]
    pub alone: bool,
}

/// A wire the move cuts: the connection, its end that stays on the page left and its end that moves (a moved
/// symbol's connection point, or a junction that goes with them).
pub(super) struct Cut {
    connection: Id<Connection>,
    stay: Endpoint,
    moving: Endpoint,
}

impl Cut {
    /// The wire cut.
    pub fn connection(&self) -> Id<Connection> {
        self.connection
    }
}

/// What a cross-page move with `keep` does to the wires that cross: the wires it cuts and the junctions that go to the
/// new page.
#[derive(Default)]
pub(super) struct Plan {
    /// The wires cut, in connection ID order.
    pub cuts: Vec<Cut>,
    /// The junctions that move, each with more of its wires at moved symbols than at symbols that stay.
    pub junctions: BTreeSet<Id<Junction>>,
}

impl Plan {
    /// Whether connection `c` is cut.
    pub fn cuts(&self, c: Id<Connection>) -> bool {
        self.cuts.iter().any(|k| k.connection == c)
    }
}

/// The plan of a move of the symbols drawing the CPs `moved` says (true for a CP a moved symbol draws), from the
/// wires `crossing` (one end at a moved CP, the other not, on the page left). Every wire between what moves and what
/// stays is cut. A junction stays with the larger part: it moves when more of its wires end at what moves (a moved CP,
/// a junction that moves) than at what stays. A net with several junctions is settled junction by junction from its
/// moved ends, so that a line which runs on past the moved symbols (a supply along the page) stays whole where it is.
pub(super) fn plan(
    tx: &TxBuilder<'_>,
    crossing: &[Id<Connection>],
    moved: &dyn Fn(&Endpoint) -> bool,
) -> Result<Plan, CmdError> {
    let mut cut: BTreeSet<Id<Connection>> = crossing.iter().copied().collect();
    // The junctions the moved symbols' wires reach, one through another, each with its wires on its page by their far
    // ends.
    let mut reached: BTreeMap<Id<Junction>, Vec<Endpoint>> = BTreeMap::new();
    let mut next: Vec<Id<Junction>> = Vec::new();
    for &cid in crossing {
        let c = tx.require::<Connection>(cid)?;
        next.extend([&c.a, &c.b].into_iter().filter_map(junction_of));
    }
    while let Some(j) = next.pop() {
        if reached.contains_key(&j) {
            continue;
        }
        let page = tx.require::<Junction>(j)?.page;
        let mut far = Vec::new();
        for cid in tx.connections_at(EndpointKey::Junction(j)) {
            let c = tx.require::<Connection>(cid)?;
            if c.page != Some(page) {
                continue;
            }
            let end = if c.a == Endpoint::Junction(j) { &c.b } else { &c.a };
            next.extend(junction_of(end));
            far.push(end.clone());
            cut.insert(cid);
        }
        reached.insert(j, far);
    }
    // A junction that moves can take its neighbour with it, never bring one back: round by round until none follows.
    let mut junctions: BTreeSet<Id<Junction>> = BTreeSet::new();
    let goes = |junctions: &BTreeSet<Id<Junction>>, e: &Endpoint| {
        moved(e) || junction_of(e).is_some_and(|j| junctions.contains(&j))
    };
    while let Some(j) = reached.iter().find_map(|(j, far)| {
        let moves = far.iter().filter(|e| goes(&junctions, e)).count();
        (!junctions.contains(j) && 2 * moves > far.len()).then_some(*j)
    }) {
        junctions.insert(j);
    }
    let mut cuts = Vec::new();
    for connection in cut {
        let c = tx.require::<Connection>(connection)?;
        let (stay, moving) = match (goes(&junctions, &c.a), goes(&junctions, &c.b)) {
            (true, false) => (&c.b, &c.a),
            (false, true) => (&c.a, &c.b),
            _ => continue,
        };
        cuts.push(Cut {
            connection,
            stay: stay.clone(),
            moving: moving.clone(),
        });
    }
    Ok(Plan { cuts, junctions })
}

/// The junction `e` names.
fn junction_of(e: &Endpoint) -> Option<Id<Junction>> {
    match e {
        Endpoint::Junction(j) => Some(*j),
        _ => None,
    }
}

/// The grid points of `path` from its first vertex toward its last, the last left out: along each horizontal or
/// vertical segment on a grid line every grid point in order; after them, for a segment on no grid line (at a pin that a
/// change of the grid left between two lines), the grid point nearest its first vertex.
fn path_points(path: &[Pt2], grid: Grid) -> Vec<Pt2> {
    let mut out: Vec<Pt2> = Vec::new();
    let mut beside: Vec<Pt2> = Vec::new();
    for w in path.windows(2) {
        let (p, q) = (w[0], w[1]);
        let along = |fixed: Nm, from: Nm, to: Nm, horizontal: bool| -> Vec<Pt2> {
            let (k0, k1) = (grid.snap(from), grid.snap(to));
            let step = if k1 >= k0 { 1 } else { -1 };
            let mut ks = Vec::new();
            let mut k = k0;
            while k != k1 {
                ks.push(k);
                k += step;
            }
            ks.into_iter()
                .filter_map(|k| grid.at(k))
                .map(|v| {
                    if horizontal {
                        Pt2::new(v, fixed)
                    } else {
                        Pt2::new(fixed, v)
                    }
                })
                .collect()
        };
        let points = if p.y == q.y && p.x != q.x && on_grid(grid, p.y) {
            along(p.y, p.x, q.x, true)
        } else if p.x == q.x && p.y != q.y && on_grid(grid, p.x) {
            along(p.x, p.y, q.y, false)
        } else {
            beside.extend(nearest_grid_point(grid, p));
            Vec::new()
        };
        for pt in points {
            if out.last() != Some(&pt) {
                out.push(pt);
            }
        }
    }
    out.extend(beside);
    out
}

/// The name of a new pair for the wire `c`: its potential's (a fallback name included; `IP` for a wire the potentials
/// do not know), else the first of its series ([`super::next_in_series`]) that no interruption point of the project
/// and none of `taken` has: the rule of a new interruption point (doc 06 §3.5).
fn pair_name(tx: &TxBuilder<'_>, c: &Connection, taken: &BTreeSet<String>) -> Ident {
    let q = ew_derive::Q::new(tx.base_model());
    let base = [&c.a, &c.b]
        .into_iter()
        .find_map(|e| match e {
            Endpoint::Cp(f, i) => ew_derive::potential_id_at(&q, EndpointKey::Cp(*f, *i)),
            Endpoint::Junction(j) => ew_derive::potential_id_at(&q, EndpointKey::Junction(*j)),
            _ => None,
        })
        .map(|p| q.get::<ew_derive::PotentialNameOf>(p).name.text.clone())
        .filter(|n| n != "?" && n.parse::<Ident>().is_ok())
        .unwrap_or_else(|| "IP".to_owned());
    let names: BTreeSet<String> = tx
        .iter::<Function>()
        .iter()
        .filter_map(|f| match &f.kind {
            FunctionKind::Ip(spec) => Some(spec.name.to_string()),
            _ => None,
        })
        .chain(taken.iter().cloned())
        .collect();
    let mut name = base;
    for _ in 0..=names.len() {
        if !names.contains(&name) {
            break;
        }
        name = super::next_in_series(&name);
    }
    name.parse::<Ident>()
        .unwrap_or_else(|_| Ident::from_input("IP").expect("IP is an identifier"))
}

/// A wire to cut, with what its pair's places are read from.
struct Job<'a> {
    k: &'a Cut,
    name: Ident,
    from: Id<Page>,
    /// Its path on the page left, from the moved end to the end that stays.
    path: Vec<Pt2>,
    /// The moving end on the new page, and the way its wire leaves it.
    arrive: Pt2,
    out: (i64, i64),
}

/// The wire of `k` as a [`Job`] on the page `to`, its pair named `name`; `old` gives an end's point before the move.
fn job<'a>(
    tx: &TxBuilder<'_>,
    k: &'a Cut,
    to: Id<Page>,
    old: &dyn Fn(&Endpoint) -> Option<Pt2>,
    name: Ident,
) -> Result<Job<'a>, CmdError> {
    let c = tx.require::<Connection>(k.connection)?;
    let no_point = || CmdError::internal("rep.move: a cut wire's end has no point");
    let from = c.page.ok_or_else(no_point)?;
    let path: Vec<Pt2> = if c.route.len() < 2 {
        vec![
            old(&k.moving).ok_or_else(no_point)?,
            old(&k.stay).ok_or_else(no_point)?,
        ]
    } else if c.b == k.moving {
        c.route.iter().rev().copied().collect()
    } else {
        c.route.clone()
    };
    let arrive = end_point(tx, &k.moving, to).ok_or_else(no_point)?;
    // The way the wire leaves the moving end: its connection point's, else the way it ran.
    let own = match &k.moving {
        Endpoint::Cp(f, i) => crate::geometry::drawn_cp(tx, *f, *i, to).and_then(|c| c.out),
        _ => None,
    };
    let (dx, dy) = (path[1].x.0 - path[0].x.0, path[1].y.0 - path[0].y.0);
    let out = match own {
        Some(o) => (o.x.0.signum(), o.y.0.signum()),
        None if dx.abs() >= dy.abs() => (dx.signum(), 0),
        None => (0, dy.signum()),
    };
    Ok(Job {
        k,
        name,
        from,
        path,
        arrive,
        out,
    })
}

/// Keeps each wire `plan` cuts as a pair of interruption points, after the move put the moved symbols and junctions on
/// `to` (`came`: which symbols, and which ends): [`cut`] for each, from left to right, so that each arrow finds the
/// wires beside it where they end. The notices that name the pairs, in the order of `plan`, as their names are taken.
#[allow(clippy::type_complexity)]
pub(super) fn cut_all(
    tx: &mut TxBuilder<'_>,
    plan: &Plan,
    keep: &KeepAsIps,
    to: Id<Page>,
    came: (&dyn Fn(Id<Representation>) -> bool, &dyn Fn(&Endpoint) -> bool),
    old: &dyn Fn(&Endpoint) -> Option<Pt2>,
    words: Vec<Text>,
) -> Result<Vec<Text>, CmdError> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut jobs: Vec<Job<'_>> = Vec::new();
    for k in &plan.cuts {
        let name = pair_name(tx, &*tx.require::<Connection>(k.connection)?, &taken);
        taken.insert(name.to_string());
        jobs.push(job(tx, k, to, old, name)?);
    }
    let is_cut = |c: Id<Connection>| plan.cuts(c);
    let now = tx.planning_model()?.clone();
    let q = ew_derive::Q::new(&now);
    // On the new page everything, or what came with the move alone while the whole still looks for its place there.
    let mut arrived = if keep.alone {
        Around::new(tx, to, came.0, &is_cut, came.1).reading(&q, to, came.0, false)
    } else {
        Around::new(tx, to, &|_| true, &is_cut, &|_| true)
            .within(tx, to)
            .reading(&q, to, &|_| true, true)
    };
    let mut left: BTreeMap<Id<Page>, Around> = BTreeMap::new();
    let grid = tx.require::<Page>(to)?.grid;
    for j in &jobs {
        let there = left.entry(j.from).or_insert_with(|| {
            Around::new(tx, j.from, &|_| true, &is_cut, &|_| true)
                .within(tx, j.from)
                .reading(&q, j.from, &|_| true, true)
        });
        there.expect(j.k.connection, &j.path);
        there.refers(&ew_derive::page_reference_room(&q, j.from, to));
        arrived.refers(&ew_derive::page_reference_room(&q, to, j.from));
        arrived.expect(j.k.connection, &super::move_places::lead(grid, j.arrive, j.out));
    }
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|i| jobs[*i].path[0]);
    // Each point in turn, then each again against all the others, until none finds a better place.
    for _ in 0..ROUNDS {
        let mut changed = false;
        for &i in &order {
            let j = &jobs[i];
            let (id, name) = (j.k.connection, j.name.to_string());
            let from = tx.require::<Page>(j.from)?.grid;
            let points = path_points(&j.path, from);
            let Some(there) = left
                .get_mut(&j.from)
                .and_then(|a| a.source(from, id, &j.path, &points, &name))
            else {
                return tx.reject(text!("refusal-rep-move-keep-no-place", words[i].clone()));
            };
            let here = arrived
                .target(grid, id, j.arrive, j.out, &name)
                .ok_or_else(|| CmdError::internal("rep.move: a cut wire's moving end is out of range"))?;
            changed |= there || here;
        }
        if !changed {
            break;
        }
    }
    let mut told = Vec::new();
    for (j, words) in jobs.iter().zip(words) {
        let id = j.k.connection;
        let places = left.get(&j.from).and_then(|a| a.place(id)).zip(arrived.place(id));
        let Some((source, target)) = places.map(|(a, b)| (a.clone(), b.clone())) else {
            return Err(CmdError::internal("rep.move: a cut wire's points have no place"));
        };
        told.push(cut(tx, j, keep, to, (source, target), words)?);
    }
    Ok(told)
}

/// How many times the points of a move look for a better place against each other.
const ROUNDS: usize = 6;

/// Keeps the wire of `job` as its pair of interruption points: the source point on the page left where the wire left
/// (`there`, [`Around::source`]), the wire led to it; the target point on `to` a stretch of wire from the moving end
/// ([`Around::target`]), the wire between them with the old wire's kind (the wire keeps its values as `own_values` says,
/// doc 13 §2.3); a fluid line's new piece takes a typed length of 0 mm where the line's was typed, and the fitting of
/// the moved end, which the line that stays gives up (doc 11 §5.4). The notice that names the pair. Refused in words: no
/// free grid point left for the source.
fn cut(
    tx: &mut TxBuilder<'_>,
    job: &Job<'_>,
    keep: &KeepAsIps,
    to: Id<Page>,
    (there, place): (Place, Place),
    words: Text,
) -> Result<Text, CmdError> {
    let Job { k, name, from, .. } = job;
    let (from, id) = (*from, k.connection);
    let c = tx.require::<Connection>(id)?;
    let moving_is_b = c.b == k.moving;
    let (source, idx) =
        super::connection::ip_at(tx, from, keep.source, name.clone(), IpDirection::Source, there.at)?;
    // The wire on the page left runs from the end that stays to the source point.
    let mut route = there.route;
    if !moving_is_b {
        route.reverse();
    }
    let ip_end = Endpoint::Cp(source, idx);
    // A fluid line's fitting at the moved end goes with that end to the new line (doc 11 §5.4).
    let mut moved_fitting = None;
    tx.update::<Connection>(k.connection, |w| {
        if moving_is_b {
            w.b = ip_end.clone();
        } else {
            w.a = ip_end.clone();
        }
        w.route = route;
        if let ConnectionKind::Fluid(line) = &mut w.kind {
            moved_fitting = if moving_is_b {
                line.fitting_b.take()
            } else {
                line.fitting_a.take()
            };
        }
    })?;
    let (target, tidx) =
        super::connection::ip_at(tx, to, keep.target, name.clone(), IpDirection::Target, place.at)?;
    let joined: Id<Connection> = tx.mint();
    // A fluid line on the new page is one tube with the line it continues (doc 11 §5.1): it takes its line kind and
    // tube, a typed length of 0 mm where that line's was typed (a tube sums its lines' lengths, §5.4), else none, and the
    // fitting of the end that moved; so a kept tube counts its length and its fittings once.
    let kind = match &c.kind {
        ConnectionKind::Fluid(line) => ConnectionKind::Fluid(Box::new(FluidLine {
            line_kind: line.line_kind.clone(),
            tube: line.tube.clone(),
            length: match line.length {
                LengthSource::Manual(_) => LengthSource::Manual(Nm(0)),
                _ => LengthSource::Missing,
            },
            fitting_a: None,
            fitting_b: moved_fitting,
            extra: Extra::new(),
        })),
        other => other.clone(),
    };
    tx.insert(Connection {
        id: joined,
        v: 1,
        a: Endpoint::Cp(target, tidx),
        b: k.moving.clone(),
        page: Some(to),
        route: place.route,
        kind,
        overrides: WireOverrides::default(),
        number: NumberSpec::default(),
        source_ref: None,
        computed: false,
        extra: Extra::new(),
    })?;
    // A junction that moved keeps its wire order with the new wire in the cut one's place.
    if let Endpoint::Junction(j) = &k.moving {
        tx.update::<Junction>(*j, |j| {
            for s in &mut j.sequence {
                if *s == k.connection {
                    *s = joined;
                }
            }
        })?;
    }
    Ok(text!("notice-rep-move-keep-pair", words, name.to_string()))
}
