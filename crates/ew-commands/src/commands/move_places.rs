// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the two interruption points of a wire that a cross-page move cuts stand (doc 06 §3.4, "The source point",
//! "The target point"): each at the end of a stretch of wire long enough for the wire's number, its name in line beyond
//! it on no wire and no symbol. A command does not know how a text is set, so a name counts by its characters; the
//! drawn page then chooses among the places kept here for each point (doc 06a §6.1, `move_keep::settle`).

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::drive_column::{FitOwner, FitShape, page_fit_items};
use ew_ids::Id;
use ew_schema::{Connection, Endpoint, Page, Representation};
use ew_units::{Grid, Nm, Pt2};

use crate::geometry::{crosses_box, end_point, on_grid, rep_body, rep_cps};
use crate::tx::TxBuilder;

/// The room of an arrow with the gap to its name, along the arrow.
const ARROW: i64 = 3_500_000;
/// The room of one character of a point's name.
const CHARACTER: i64 = 1_400_000;
/// Half the height of the room of an arrow and its name.
const HALF_HEIGHT: i64 = 2_000_000;
/// The height of a point's cross-reference.
const REFERENCE: i64 = 3_500_000;
/// The room between two arrows one over the other.
const PITCH: i64 = 5_000_000;
/// The room of a wire's number, the two steps the text placer keeps beside it left out.
const NUMBER: i64 = 8_000_000;
/// How many grid steps, and how many times [`PITCH`] beside the wire, a point goes on to look for a clear place.
const REACH: i64 = 40;
const ASIDE: i64 = 12;
/// What it costs that a text or an arrow lies on something, that a wire is too short for its number, and that a text
/// lies on a wire whose own point is still to be placed; a crossing of two wires costs one, so that an arrow leaves a
/// bundle of wires across them rather than have its name on one.
const COVERED: usize = 4;
const TO_COME: usize = 2;
/// How many steps farther a point goes rather than have its name before its connection point.
const BEFORE: i64 = 12;
/// How many steps farther a point goes for a stretch as long as a number needs where its wire prints none: a point close
/// to its wire's turn stands among the texts of the symbols beside it.
const SHORT: i64 = 4;
/// How many places of a point are kept for the drawn page to choose from.
const PLACES: usize = 40;

/// `nm` in whole steps of `grid`, rounded up.
fn steps(grid: Grid, nm: i64) -> i64 {
    let step = (grid.num() / grid.den()).max(1);
    i64::try_from(u64::try_from(nm).unwrap_or(0).div_ceil(step)).unwrap_or(1)
}

/// The straight stretch that prints a wire's number, in steps of `grid`.
fn stand_off(grid: Grid) -> i64 {
    steps(grid, NUMBER) + 2
}

/// The grid point `(dx, dy)` steps from the grid point `p`.
fn shifted(grid: Grid, p: Pt2, (dx, dy): (i64, i64)) -> Option<Pt2> {
    Some(Pt2::new(
        grid.at(grid.snap(p.x).checked_add(dx)?)?,
        grid.at(grid.snap(p.y).checked_add(dy)?)?,
    ))
}

/// The way from `p` to `q` along an axis as a unit step; `None` for two points on no common line, or one point.
fn way(p: Pt2, q: Pt2) -> Option<(i64, i64)> {
    let (dx, dy) = (q.x.0 - p.x.0, q.y.0 - p.y.0);
    ((dx == 0) != (dy == 0)).then(|| (dx.signum(), dy.signum()))
}

/// `path` without a vertex equal to the one before it and without the middle one of three on one line.
fn tidy(path: impl IntoIterator<Item = Pt2>) -> Vec<Pt2> {
    let mut out: Vec<Pt2> = Vec::new();
    for p in path {
        if out.last() == Some(&p) {
            continue;
        }
        while let [.., a, b] = out[..]
            && way(a, b).is_some()
            && way(a, b) == way(b, p)
        {
            out.pop();
        }
        out.push(p);
    }
    out
}

/// What it costs that two stretches of wire, each along an axis, meet: nothing apart, one for a crossing, twice
/// [`COVERED`] where one ends on the other or runs along it, which reads as a connection.
fn meet((a, b): (Pt2, Pt2), (c, d): (Pt2, Pt2)) -> usize {
    let apart = |a: Nm, b: Nm, c: Nm, d: Nm| a.max(b) < c.min(d) || c.max(d) < a.min(b);
    let within = |v: Nm, a: Nm, b: Nm| a.min(b) < v && v < a.max(b);
    if apart(a.x, b.x, c.x, d.x) || apart(a.y, b.y, c.y, d.y) {
        return 0;
    }
    let crossed =
        within(c.x, a.x, b.x) && within(a.y, c.y, d.y) || within(a.x, c.x, d.x) && within(c.y, a.y, b.y);
    if crossed { 1 } else { 2 * COVERED }
}

/// The length of a point's name or cross-reference.
fn length(text: &str) -> i64 {
    CHARACTER * i64::try_from(text.chars().count()).unwrap_or(0)
}

fn corners([x0, y0, x1, y1]: [i64; 4]) -> (Pt2, Pt2) {
    (Pt2::new(Nm(x0), Nm(y0)), Pt2::new(Nm(x1), Nm(y1)))
}

fn stretches(path: &[Pt2]) -> impl Iterator<Item = (Pt2, Pt2)> + '_ {
    path.windows(2).map(|w| (w[0], w[1]))
}

/// What the interruption points of a move keep clear of on one page.
#[derive(Default)]
pub(super) struct Around {
    /// The page's drawing area, where the points keep to it: on the page left and on the page reached.
    area: Option<[i64; 4]>,
    /// The bodies of the symbols.
    bodies: Vec<[i64; 4]>,
    /// The texts of the symbols (tags, function texts, the names of their pins) and the page's free texts.
    texts: Vec<[i64; 4]>,
    /// The length of the points' cross-references, the longest of them.
    reference: i64,
    /// The stretches of the wires.
    wires: Vec<(Pt2, Pt2)>,
    /// The pins and the junctions: no point stands on one.
    points: BTreeSet<Pt2>,
    /// The points placed, each with the boxes of its arrow and its name.
    placed: BTreeMap<Id<Connection>, (Place, Vec<[i64; 4]>)>,
    /// The places of each point placed, the best first ([`Around::keep`]).
    places: BTreeMap<Id<Connection>, Vec<Place>>,
    /// The wires cut whose points are still to be placed: where each runs now.
    to_come: BTreeMap<Id<Connection>, Vec<(Pt2, Pt2)>>,
}

/// A place found for a point.
struct Found {
    /// The marks it takes its wire off, which weigh more than all else; its faults, how far it lies and which way its name
    /// stands.
    cost: (usize, usize, i64, i64),
    place: Place,
    /// The boxes of its arrow.
    boxes: Vec<[i64; 4]>,
    /// Its wire is too short for the number it prints.
    short: bool,
}

/// A wire a move cuts, as the places of its points are sought.
pub(super) struct CutWire<'a> {
    pub id: Id<Connection>,
    /// The name of its points.
    pub name: &'a str,
    /// Whether it prints a number, which needs a straight stretch.
    pub numbered: bool,
    /// The marks on the page left that list it, each by its point and whether its line runs across the page: a cable's
    /// mark and an annotation of several wires, which the wire that stays goes on crossing.
    pub marks: &'a [(Pt2, bool)],
}

/// The boxes of an arrow's body and its name, and the places its cross-reference may take.
type Drawn = ([[i64; 4]; 2], [[i64; 4]; 4]);

/// The place of an interruption point: its connection point, and the wire to it from the end it joins (empty: to be
/// routed).
#[derive(PartialEq, Clone)]
pub(super) struct Place {
    pub at: Pt2,
    pub route: Vec<Pt2>,
}

impl Around {
    /// What stands on `page`: the symbols `of` says, and the junctions and wires whose ends `ends` says, but for the
    /// wires `cut`, which get their places here.
    pub fn new(
        tx: &TxBuilder<'_>,
        page: Id<Page>,
        of: &dyn Fn(Id<Representation>) -> bool,
        cut: &dyn Fn(Id<Connection>) -> bool,
        ends: &dyn Fn(&Endpoint) -> bool,
    ) -> Around {
        let mut around = Around::default();
        for id in tx.reps_on_page(page) {
            if let Some(rep) = tx.get::<Representation>(id).filter(|r| of(r.id)) {
                around.bodies.extend(rep_body(tx, &rep));
                around.points.extend(rep_cps(tx, &rep).into_iter().map(|c| c.pos));
            }
        }
        around.points.extend(
            (tx.junctions_on_page(page).into_iter())
                .map(Endpoint::Junction)
                .filter(|j| ends(j))
                .filter_map(|j| end_point(tx, &j, page)),
        );
        for id in tx.connections_on_page(page) {
            let Some(c) = tx
                .get::<Connection>(id)
                .filter(|c| !cut(c.id) && ends(&c.a) && ends(&c.b))
            else {
                continue;
            };
            if c.route.is_empty() {
                let ends = end_point(tx, &c.a, page).zip(end_point(tx, &c.b, page));
                around.wires.extend(ends.filter(|(a, b)| way(*a, *b).is_some()));
            } else {
                around.wires.extend(stretches(&c.route));
            }
        }
        around
    }

    /// Keeps the points off the texts of the symbols on `page` that `of` says, and with `free` off the page's free texts,
    /// each taken as a column's fit takes it ([`page_fit_items`]).
    pub fn reading(
        mut self,
        q: &ew_derive::Q,
        page: Id<Page>,
        of: &dyn Fn(Id<Representation>) -> bool,
        free: bool,
    ) -> Around {
        let items = page_fit_items(q, page, &|r, _| !of(r), &BTreeSet::new());
        self.texts
            .extend(items.into_iter().filter_map(|i| match (i.shape, i.owner) {
                (_, FitOwner::Text) if !free => None,
                (FitShape::Text(r), FitOwner::Device(_) | FitOwner::Text) => {
                    Some([r.min().x.0, r.min().y.0, r.max().x.0, r.max().y.0])
                }
                _ => None,
            }));
        self
    }

    /// Keeps the room of the cross-reference `text` at each point.
    pub fn refers(&mut self, text: &str) {
        self.reference = self.reference.max(length(text));
    }

    /// Keeps the points inside the drawing area of `page`, which `q` holds: a page the move makes too.
    pub fn within(mut self, q: &ew_derive::Q, page: Id<Page>) -> Around {
        self.area = ew_derive::drive_column::drawing_area(q, page)
            .map(|r| [r.min().x.0, r.min().y.0, r.max().x.0, r.max().y.0]);
        self
    }

    /// Says that the cut wire `c` runs along `path` until its point is placed.
    pub fn expect(&mut self, c: Id<Connection>, path: &[Pt2]) {
        self.to_come.insert(c, stretches(path).collect());
    }

    /// The boxes of the arrows placed and of their names.
    fn arrows(&self) -> impl Iterator<Item = &[i64; 4]> {
        self.placed.values().flat_map(|(_, boxes)| boxes)
    }

    /// The stretches of the wires, those of the points placed too.
    fn wires(&self) -> impl Iterator<Item = (Pt2, Pt2)> + '_ {
        let led = self.placed.values().flat_map(|(p, _)| stretches(&p.route));
        self.wires.iter().copied().chain(led)
    }

    /// Whether a pin, a junction or a point placed stands at `at`.
    fn held(&self, at: Pt2) -> bool {
        self.points.contains(&at) || self.placed.values().any(|(p, _)| p.at == at)
    }

    /// The places of the point of `cut`, the one it stands at first; none before it is placed.
    pub fn places(&self, cut: Id<Connection>) -> &[Place] {
        self.places.get(&cut).map_or(&[], Vec::as_slice)
    }

    /// Sets the point of `cut` at the best of the places `found`, of equals the first, and keeps the next best, at most
    /// [`PLACES`], one for a grid point: none that takes the wire off a mark the best one leaves it on, none too short for
    /// the wire's number, and none beside a place whose wire is still to be routed. Whether the point stands elsewhere
    /// than at `before`; `None` for no place.
    fn keep(&mut self, cut: Id<Connection>, before: Option<&Place>, mut found: Vec<Found>) -> Option<bool> {
        found.sort_by_key(|f| f.cost);
        let mut found = found.into_iter();
        let best = found.next()?;
        let mut seen = BTreeSet::from([best.place.at]);
        let next = found
            .filter(|f| !best.place.route.is_empty() && f.cost.0 == best.cost.0 && !f.short)
            .filter(|f| seen.insert(f.place.at))
            .map(|f| f.place)
            .take(PLACES - 1);
        let places = std::iter::once(best.place.clone()).chain(next).collect();
        self.places.insert(cut, places);
        let changed = before != Some(&best.place);
        self.placed.insert(cut, (best.place, best.boxes));
        Some(changed)
    }

    /// What it costs that the box `b` lies on what stands here, with `path` the wire that ends at its arrow.
    fn on(&self, [x0, y0, x1, y1]: [i64; 4], path: &[Pt2]) -> usize {
        let (lo, hi) = corners([x0, y0, x1, y1]);
        let over = |b: &&[i64; 4]| b[0] < x1 && x0 < b[2] && b[1] < y1 && y0 < b[3];
        let through = |s: &(Pt2, Pt2)| crosses_box(s.0, s.1, lo, hi);
        let outside = (self.area.iter()).filter(|a| x0 < a[0] || y0 < a[1] || x1 > a[2] || y1 > a[3]);
        let fixed = outside.count()
            + (self.bodies.iter().chain(&self.texts).chain(self.arrows()))
                .filter(over)
                .count()
            + self.wires().filter(through).count()
            + stretches(path).filter(through).count();
        COVERED * fixed + TO_COME * self.to_come.values().flatten().filter(|s| through(s)).count()
    }

    /// The least faults of an arrow at `at` whose body and name run along `way` ([`arrows`]), with `path` the wire that
    /// ends at it: what its body, its name and its cross-reference lie on, and what of the page the wire's `new` stretch
    /// runs into; with which way that is, and the boxes of its body and its name (its reference moves
    /// aside for what comes later).
    fn best(&self, at: Pt2, name: &str, way: i64, path: &[Pt2], new: &[Pt2]) -> (usize, i64, Vec<[i64; 4]>) {
        let into = |b: &&[i64; 4], path: &[Pt2]| {
            let (lo, hi) = corners(**b);
            stretches(path).any(|(p, q)| crosses_box(p, q, lo, hi))
        };
        // Another wire placed at the same pin leaves it along the same line: they part where the first turns.
        let mate = |p: &&(Place, Vec<[i64; 4]>)| p.0.route.last() == path.last();
        let others = || {
            let led = self.placed.values().filter(|p| !mate(p));
            (self.wires.iter().copied()).chain(led.flat_map(|(p, _)| stretches(&p.route)))
        };
        let wire = COVERED * self.arrows().filter(|b| into(b, path)).count()
            + COVERED
                * self
                    .bodies
                    .iter()
                    .chain(&self.texts)
                    .filter(|b| into(b, new))
                    .count()
            + stretches(new)
                .map(|s| others().map(|w| meet(s, w)).sum::<usize>())
                .sum::<usize>();
        // The text placer keeps a name off the first place of another arrow's cross-reference.
        let slot = slot(at, way, self.reference);
        let meets = |a: &[i64; 4], b: &[i64; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
        let slots: Vec<[i64; 4]> = (self.placed.values())
            .map(|(p, _)| self::slot(p.at, way, self.reference))
            .collect();
        // A wire through another's point reads as joined to it: of two at one pin the second parts before the first ends.
        let within = |a: Nm, v: Nm, b: Nm| a.min(b) <= v && v <= a.max(b);
        let holds = |path: &[Pt2], p: Pt2| {
            stretches(path).any(|(a, b)| within(a.x, p.x, b.x) && within(a.y, p.y, b.y))
        };
        let through = |p: &&(Place, Vec<[i64; 4]>)| holds(new, p.0.at) || mate(p) && holds(&p.0.route, at);
        // So does a point that stands on another wire.
        let stands = others().filter(|(a, b)| holds(&[*a, *b], at)).count();
        let wire = wire + 2 * COVERED * (self.placed.values().filter(through).count() + stands);
        let mut best: Option<(usize, i64, Vec<[i64; 4]>)> = None;
        for (nth, ([body, words], references)) in (0..).zip(arrows(at, name, way, self.reference)) {
            let mut faults = wire + self.on(body, path) + self.on(words, path);
            faults += TO_COME * slots.iter().filter(|s| meets(s, &words)).count();
            faults += TO_COME * self.arrows().filter(|b| meets(b, &slot)).count();
            if references.into_iter().all(|r| self.on(r, path) > 0) {
                faults += COVERED;
            }
            if best.as_ref().is_none_or(|(f, ..)| faults < *f) {
                best = Some((faults, nth, vec![body, words]));
            }
        }
        best.unwrap_or_default()
    }

    /// The place of the source point of a wire whose old path ran along `path` from its moved end to the
    /// end that stays: on the path (`points`, its grid points in order), on its line past the moved end (what moved has
    /// left the room), or beside one of these, the wire turned there. One where the wire still crosses each of its marks
    /// before all others; of these the one with the fewest faults, a wire too short for its number one of them; of these
    /// the nearest to where the wire left. Whether the place changed; `None` without a free point. Asked again it chooses
    /// anew against what has been placed since.
    pub fn source(&mut self, grid: Grid, cut: &CutWire<'_>, path: &[Pt2], points: &[Pt2]) -> Option<bool> {
        self.to_come.remove(&cut.id);
        let before = self.placed.remove(&cut.id).map(|(p, _)| p);
        let need = stand_off(grid);
        let drawn = stretches(path)
            .all(|(p, q)| way(p, q).is_some_and(|(dx, _)| on_grid(grid, if dx == 0 { p.x } else { p.y })))
            && path.iter().all(|p| on_half(grid, *p));
        let crosses =
            |path: &[Pt2], (at, across): (Pt2, bool)| ew_drafting::marks::crossing(path, at, across);
        let marks: Vec<(Pt2, bool)> = (cut.marks.iter().copied())
            .filter(|m| drawn && crosses(path, *m).is_some())
            .collect();
        let mut found: Vec<Found> = Vec::new();
        // A point at the end of `kept`, whose stretch `new` the page has not drawn before.
        let mut offer = |around: &Around, at: Pt2, kept: &[Pt2], new: &[Pt2], far: i64| {
            if around.held(at) {
                return;
            }
            let short = drawn && !prints_number(grid, kept);
            let crossed: Vec<Pt2> = (marks.iter())
                .filter_map(|m| Some((m, crosses(kept, *m)?)))
                .map(|((at, across), c)| {
                    if *across {
                        Pt2::new(c, at.y)
                    } else {
                        Pt2::new(at.x, c)
                    }
                })
                .collect();
            let lost = marks.len() - crossed.len();
            let (faults, nth, boxes) = around.best(at, cut.name, 1, kept, new);
            // Where a mark's line crosses the wire it prints the core's name.
            let on_mark = |c: &&Pt2| {
                let on = |b: &[i64; 4]| b[0] <= c.x.0 && c.x.0 <= b[2] && b[1] <= c.y.0 && c.y.0 <= b[3];
                boxes.iter().any(on)
            };
            let faults = faults + COVERED * crossed.iter().filter(on_mark).count();
            found.push(Found {
                cost: (
                    lost,
                    faults + COVERED * usize::from(short && cut.numbered),
                    far + BEFORE * nth + SHORT * i64::from(short && !cut.numbered),
                    nth,
                ),
                place: Place {
                    at,
                    route: kept.to_vec(),
                },
                boxes,
                short: short && cut.numbered,
            });
        };
        if !drawn {
            for (far, at) in (0..).zip(points) {
                offer(self, *at, &[], &[], far);
            }
        } else {
            let back: Vec<Pt2> = path.iter().rev().copied().collect();
            // The wire up to each point of its path, then led on past its moved end; each with what of it is new.
            let mut ends: Vec<(i64, Vec<Pt2>, Vec<Pt2>)> = (0..REACH)
                .zip(points)
                .filter_map(|(far, at)| {
                    let (kept, _) = crate::geometry::split_route(&back, *at)?;
                    Some((far, kept, Vec::new()))
                })
                .collect();
            if let [first, second, ..] = path
                && let Some((dx, dy)) = way(*second, *first)
            {
                ends.extend((1..=need).filter_map(|n| {
                    let end = shifted(grid, *first, (dx * n, dy * n))?;
                    let kept = tidy(back.iter().copied().chain([end]));
                    Some((n, kept, vec![*first, end]))
                }));
            }
            for (far, kept, new) in ends {
                let Some((&at, before)) = kept.split_last() else {
                    continue;
                };
                offer(self, at, &kept, &new, far);
                // Beside a level wire over it or under it; beside an upright one to the right, past the wires there.
                let Some((dx, _)) = before.last().and_then(|p| way(*p, at)) else {
                    continue;
                };
                for by in turns(grid, dx, 1) {
                    if let Some(end) = shifted(grid, at, by) {
                        let turned: Vec<Pt2> = kept.iter().copied().chain([end]).collect();
                        let turn: Vec<Pt2> = if new.is_empty() {
                            vec![at, end]
                        } else {
                            new.iter().copied().chain([end]).collect()
                        };
                        offer(self, end, &turned, &turn, far + 2 * (by.0 + by.1).abs());
                    }
                }
            }
        }
        self.keep(cut.id, before.as_ref(), found)
    }

    /// The place of the target point of a wire that leaves `pin` along `out`: far enough out for the
    /// wire's number, farther where a name nearer stands across the way, else beside its line ([`turns`]). The one with
    /// the fewest faults, of these the nearest.
    pub fn target(&mut self, grid: Grid, cut: &CutWire<'_>, pin: Pt2, (dx, dy): (i64, i64)) -> Option<bool> {
        self.to_come.remove(&cut.id);
        let before = self.placed.remove(&cut.id).map(|(p, _)| p);
        let need = stand_off(grid);
        let routed = on_grid(grid, pin.x) && on_grid(grid, pin.y);
        let mut found: Vec<Found> = Vec::new();
        for n in 2..=need + REACH {
            let Some(corner) = shifted(grid, pin, (dx * n, dy * n)) else {
                continue;
            };
            for by in [(0, 0)].into_iter().chain(turns(grid, dx, -1)) {
                let aside = (by.0 + by.1).abs();
                let Some(at) = shifted(grid, corner, by) else {
                    continue;
                };
                if self.held(at) {
                    continue;
                }
                let route = tidy([at, corner, pin]);
                let (faults, nth, boxes) = self.best(at, cut.name, -1, &route, &route);
                let short = !prints_number(grid, &route);
                let faults = faults + COVERED * usize::from(short && cut.numbered);
                let route = if routed { route } else { Vec::new() };
                found.push(Found {
                    cost: (
                        0,
                        faults,
                        (n - need).abs()
                            + 2 * aside
                            + BEFORE * nth
                            + SHORT * i64::from(short && !cut.numbered),
                        nth,
                    ),
                    place: Place { at, route },
                    boxes,
                    short: short && cut.numbered,
                });
            }
        }
        self.keep(cut.id, before.as_ref(), found)
    }
}

/// The turns of a wire before its point, in steps, the nearest first: over and under a level wire (`dx` not 0), and to
/// the side an arrow stands on, `way`, of an upright one, past the wires beside it.
fn turns(grid: Grid, dx: i64, way: i64) -> Vec<(i64, i64)> {
    let pitch = steps(grid, PITCH);
    if dx == 0 {
        (1..=ASIDE * pitch).map(|n| (way * n, 0)).collect()
    } else {
        (1..=ASIDE)
            .flat_map(|n| [(0, -n * pitch), (0, n * pitch)])
            .collect()
    }
}

/// Whether both coordinates of `p` are positions of the half grid (a route's corner may stand between two lines).
fn on_half(grid: Grid, p: Pt2) -> bool {
    crate::geometry::on_half_grid(grid, p.x) && crate::geometry::on_half_grid(grid, p.y)
}

/// Whether a stretch of `path` has room for the wire's number.
fn prints_number(grid: Grid, path: &[Pt2]) -> bool {
    let along = |p: Nm, q: Nm| (grid.snap(p) - grid.snap(q)).abs();
    stretches(path).any(|(p, q)| along(p.x, q.x) + along(p.y, q.y) >= stand_off(grid))
}

/// The first stretch of a wire that leaves `pin` along `out`, as long as its number needs.
pub(super) fn lead(grid: Grid, pin: Pt2, (dx, dy): (i64, i64)) -> Vec<Pt2> {
    let n = stand_off(grid);
    [Some(pin), shifted(grid, pin, (dx * n, dy * n))]
        .into_iter()
        .flatten()
        .collect()
}

/// The place the arrow's symbol gives its cross-reference, under its body and the line on the other side of the
/// connection point, `long` its length.
fn slot(at: Pt2, way: i64, long: i64) -> [i64; 4] {
    let (x, y) = (at.x.0, at.y.0);
    let [a, b] = [x + way * ARROW, x - way * (long - ARROW)];
    [a.min(b), y, a.max(b), y + REFERENCE + ARROW / 2]
}

/// The room of an arrow named `name` that points right, its body from its connection point `at` along `way` (1: a
/// source, at its tail; -1: a target, at its tip): its body and its name, in line beyond the body, else before the
/// connection point, where the text placer sets it when something stands beyond; each with the places its
/// cross-reference, `long`, may take: under and over the line on the other side of the body than the name, then under
/// and over the name.
fn arrows(at: Pt2, name: &str, way: i64, long: i64) -> [Drawn; 2] {
    let span = |(from, to): (i64, i64), (over, under): (i64, i64)| {
        let (a, b) = (at.x.0 + way * from, at.x.0 + way * to);
        [a.min(b), at.y.0 + over, a.max(b), at.y.0 + under]
    };
    let level = (-HALF_HEIGHT, HALF_HEIGHT);
    let (length, high) = (length(name), REFERENCE);
    let (before, beyond) = ((-long, 0), (ARROW, ARROW + long));
    [
        ((ARROW, ARROW + length), before, beyond),
        ((-length, 0), beyond, before),
    ]
    .map(|(words, free, along)| {
        (
            [span((0, ARROW), level), span(words, level)],
            [
                span(free, (0, high)),
                span(free, (-high, 0)),
                span(along, (HALF_HEIGHT, HALF_HEIGHT + high)),
                span(along, (-HALF_HEIGHT - high, -HALF_HEIGHT)),
            ],
        )
    })
}
