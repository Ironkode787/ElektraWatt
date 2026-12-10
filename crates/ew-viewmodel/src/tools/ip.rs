// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IP tool (`ip`; doc 06 §3.5, §4.5) and the naming rules it shares with the Wire tool's end in an
//! interruption point.
//!
//! | State | Event | Next | Output |
//! |---|---|---|---|
//! | floating | `PointerMove` or `CursorMove` to p | floating | `Transient`: the IP symbol's outline at the grid point nearest to p, a `cp` marker, a label `<name> <direction>` |
//! | floating | `Key(RotateCw, RotateCcw, MirrorX, MirrorY, NextVariant)` | floating | the orientation as the Place tool turns it; `Transient` |
//! | floating | `Key(ToggleDirection)` (D) | floating | the direction source ⇄ target (an undirected point becomes a source); on a starred point the star is cleared and D steps on from source; `Transient` |
//! | floating | `Key(ToggleStar)` | floating | the star source toggled (the host refuses it for an external point); while it is on the point is a source, the tool's direction kept for after it; `Transient` |
//! | floating | `Text(s)` (`ip.name`) | floating | the name is `s`; `Transient` |
//! | floating | `Dwell { ms ≥ 80 }` | floating | `Preview` of the command a click commits |
//! | floating | `Press` primary or `Activate`, the ghost's CP on a free grid point, or Alt held | floating | `Commit(ip.place …)`; sticky |
//! | floating | `Press` primary or `Activate`, the ghost's CP on a pin | floating | `Commit(connection.draw_to_ip {a: the pin, route: []} …)`, an external point's with its `external`; on a box's upper or lower side the point stood off with its route (see below); sticky |
//! | floating | `Press` primary or `Activate`, the ghost's CP on another interruption point | floating | refused by the host ([`IpTool::refusal`]): nothing committed, the ghost stays |
//! | floating | `Escape` | — | `None` (the host returns to Select) |
//!
//! **The name** is the typed one, unchanged; else, while a point of the project waits for a partner of the tool's
//! direction (a target without a source for a source, a source without a target for a target;
//! [`ProjectIps::waiting`]), that name; else a proposal from a base ([`proposal_base`]; an external point's
//! is `IP`): the derived potential name of the page's CP that lies exactly under the ghost's CP when it is
//! given (not a fallback), else the last name this tool or the Wire tool's P committed, else that potential's fallback
//! name, else `IP`; then, while an interruption point of the project already has the proposal, the next name of its
//! numbered series ([`next_in_series`]: `24VDC-1` → `24VDC-2`, `L` → `L-1`), so that a new name never joins two points.
//! **The direction** is one state of the tool, the one the tool options card shows and the next click places, wherever
//! it lands: `source` while the star is on (a star source is a source point), `target` while an external reference is
//! set (an external point is a target), the tool's direction otherwise, which both keep for after them. It **starts as
//! `source`**, as a new pair begins with its source, unless the name typed for the point has its source already: then
//! `target` (a name has one source). The same rule starts it again when a name is typed, unless a person chose the
//! direction (D, the card's Source and Target, `tool.ip_direction`): a chosen one stays for the next placements and
//! names, a `target` too while its name has no source yet; erasing the name leaves it. After a placed source of
//! a typed name it turns `target`, as the name has its source now, and the rule holds again. After a commit the star
//! is cleared and the committed name and direction (an external point's are not) are remembered ([`IpMemory`], kept by
//! the host across tools); **a typed name stays until it is changed**, so the next click places the target of that
//! name, and the clicks after it further targets of the same source; without a typed name, a target proposed by a name
//! that has a source keeps that name (no "24V-1" that nothing feeds). **Room for the
//! texts:** a point whose arrow, name or cross-reference would print over another point's ([`ip_footprint`]) is
//! refused with the reason, unless Alt is held.
//!
//! **External connection points** (FR-XRF-012): while the host has set an external reference, the ghost and the
//! commit use the external-arrow symbol the host gives, `ip.place` and `connection.draw_to_ip` carry `external`, and
//! the star is refused.
//!
//! **A drop on a pin connects** (FR-CON-003): when the ghost's CP lies exactly on a CP of the
//! page that no interruption point draws (a pin, free or wired), the click commits `connection.draw_to_ip` with that
//! CP as `a` and an empty route (a route-less wire of length zero, one undo step), and the ghost says so ("connects
//! to -102F2:14"); Alt (held on the last pointer move or the press, or `canvas.activate_alt`) places the point free
//! with `ip.place`. An external connection point connects the same way. On the CP of another interruption
//! point the click is refused in words.
//!
//! **On a drawn box's pin** (doc 06 §3.5) EW's two forms, which are never turned, never lie along or in the
//! box: on a pin of its lower side the point stands one grid step below the pin, on its upper side two steps above
//! it, joined by a straight wire (`connection.draw_to_ip` with that route, [`IpTool::stand_off`]; the ghost shows it
//! there); on its left side a target, on its right side a source stands on the pin as on any other; a source on the
//! left side or a target on the right side would point into the box and is refused in words, Alt placing it free.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_api::checks::rules::pot::MARK_BESIDE_PIN_NM;
use ew_api::commands::{Command as _, DrawToIp, PlaceIp};
use ew_api::geometry::{Dir, orient_point, orient_then};
use ew_api::output::{PageTables, SymbolShape, TableCp, TableEnd, TablePotential, Uuid};
use ew_api::{AnyCommand, next_in_series};
use serde_json::{Value, json};

use super::wire::{PageGridMap, WireTarget};
use super::{
    Anchor, Button, CanvasEvent, Ghost, MarkerKind, Overlay, OverlayItem, Tool, ToolCx, ToolKey, ToolOutput,
    orient2,
};
use crate::canvas::CanvasPage;
use crate::key;

/// The footprint of an interruption point whose arrow's tip is at `tip` (sheet nm), as three rectangles
/// `[x0, y0, x1, y1]`: the arrow, the name above it and the cross-reference below it (doc 06: the name centred over
/// the arrow, the reference right-aligned at the tip on a source and left-aligned at the tail on a target). The
/// texts are measured by rule of thumb, 1.4 mm a character at their 2.5 mm height, and the reference is given the
/// room of a folio and a cell ("102-B0") whether the point has a partner yet or not: it gets one. Two points whose
/// footprints meet print over each other.
fn ip_footprint(tip: (i64, i64), target: bool, name: &str) -> [[i64; 4]; 3] {
    const MM: i64 = 1_000_000;
    let (x, y) = tip;
    let half = (i64::try_from(name.chars().count())
        .unwrap_or(i64::MAX / MM)
        .max(2)
        * 14
        * MM
        / 10)
        / 2;
    let reference = if target {
        [x - 4 * MM, x + 5 * MM]
    } else {
        [x - 9 * MM, x]
    };
    [
        [x - 4 * MM, y - 3 * MM / 2, x, y + 3 * MM / 2],
        [x - 2 * MM - half, y - 9 * MM / 2, x - 2 * MM + half, y - 2 * MM],
        [reference[0], y + 2 * MM, reference[1], y + 9 * MM / 2],
    ]
}

/// Whether any rectangle of `a` overlaps any of `b` (edges that only touch do not).
fn footprints_meet(a: &[[i64; 4]; 3], b: &[[i64; 4]; 3]) -> bool {
    a.iter().any(|p| {
        b.iter()
            .any(|q| p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3])
    })
}

/// The direction of an interruption point.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IpDir {
    /// `source`.
    #[default]
    Source,
    /// `target`.
    Target,
    /// `undirected`.
    Undirected,
}

impl IpDir {
    /// Every direction.
    pub const ALL: [IpDir; 3] = [IpDir::Source, IpDir::Target, IpDir::Undirected];

    /// The word of `ip.place`'s `direction`, the transcript and the describe text.
    pub fn word(self) -> &'static str {
        match self {
            IpDir::Source => "source",
            IpDir::Target => "target",
            IpDir::Undirected => "undirected",
        }
    }

    /// The direction of its word (`source`, `target`, `undirected`).
    pub fn from_word(w: &str) -> Option<IpDir> {
        IpDir::ALL.into_iter().find(|d| d.word() == w)
    }

    /// D's next direction: source and target, to and fro; an undirected point becomes a source. (D went on to
    /// undirected after target. A person who pressed D for "target" on a point the tool had already made a target
    /// got an undirected one, whose arrow takes its wire at the tail. Undirected
    /// is a choice of the point's Direction in Properties.)
    pub fn next(self) -> IpDir {
        match self {
            IpDir::Source => IpDir::Target,
            IpDir::Target | IpDir::Undirected => IpDir::Source,
        }
    }
}

/// What the host remembers of the last committed interruption point (the IP tool and the Wire tool's P), and the
/// name typed for the next one.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct IpMemory {
    /// The last committed name.
    pub last_name: Option<String>,
    /// The last committed direction.
    pub last_direction: IpDir,
    /// The name typed in Tool options (`ip.name`) that is still to be used: the next point the IP tool or the Wire
    /// tool's P places takes it unchanged. The points the IP tool places leave it standing, as the field shows it, so
    /// the next click places the partner of that name and a pair needs its name typed once, and the clicks
    /// after the pair place further targets of its source; an external point takes it. It outlives a switch of
    /// tools, so a name typed with the IP tool armed names the end of the next wire ended with P, which takes it.
    pub typed: Option<String>,
}

/// A ghost's pin at the page point `p` of the page of `tables`, as the page will draw it: on the grid's own number
/// where it lies within 1 nm of a grid position (`Grid::settle_point`, docs/design/06a-drafting.md §2.1), so that it
/// meets the page's pins and wires by equal numbers.
pub(super) fn pin_point(tables: &PageTables, p: (i64, i64)) -> (i64, i64) {
    use ew_units::{Grid, Nm, Pt2};
    let grid = u64::try_from(tables.grid.0)
        .ok()
        .zip(u64::try_from(tables.grid.1).ok())
        .and_then(|(n, d)| Grid::new(n, d).ok());
    match grid {
        Some(g) => {
            let q = g.settle_point(Pt2::new(Nm(p.0), Nm(p.1)));
            (q.x.0, q.y.0)
        }
        None => p,
    }
}

/// What an interruption point whose CP lands on the page point `c` does with the CPs of `tables` there: the one rule
/// of every tool that sets interruption points (the IP tool, the Supply tool's marks). `None` where no CP lies there.
/// On the CP of an interruption point it is refused, Alt (`free`) or not (16a P10: no point stacked on another);
/// on another CP (a pin, free or wired) it joins the first in the tables' order, `Free` with Alt; but where the tool
/// draws EW's two forms (`forms`), an arrow that would point into a drawn box from its side is refused (`target`: the
/// point is a target, asked only there).
pub(super) fn drop_on_cp(
    tables: &PageTables,
    c: (i64, i64),
    forms: bool,
    free: bool,
    target: impl FnOnce() -> bool,
) -> Option<DropOn> {
    let under: Vec<&TableCp> = tables.cps.iter().filter(|x| x.at == c).collect();
    // An interruption point's CP anywhere among them refuses, whatever the tables' order (after a connecting drop
    // the new point's CP and the pin coincide).
    let ip_name = under.iter().find_map(|x| {
        tables
            .reps
            .iter()
            .find(|r| r.id == x.rep)
            .and_then(|r| r.ip.as_ref())
            .map(|ip| ip.name.clone())
    });
    if let Some(name) = ip_name {
        return Some(DropOn::Refused(crate::strings::format(
            key!("notice-ip-on-ip"),
            &[&name],
        )));
    }
    let pin = under.first()?;
    if free {
        return Some(DropOn::Free);
    }
    let words = |k| crate::strings::format(k, &[&crate::describe::pin_in_sentence(&pin.label)]);
    Some(match (box_side(tables, pin, forms), target()) {
        (Some(Dir::Left), false) => DropOn::Refused(words(key!("notice-ip-into-box-source"))),
        (Some(Dir::Right), true) => DropOn::Refused(words(key!("notice-ip-into-box-target"))),
        _ => DropOn::Pin((*pin).clone()),
    })
}

/// The way `pin` leaves its drawn box, where it is a pin on a box's side of `tables` and the tool draws EW's two forms
/// (`forms`), whose arrow is never turned (doc 06 §3.5); `None` for a pin of a symbol, or with a symbol the person
/// turns.
pub(super) fn box_side(tables: &PageTables, pin: &TableCp, forms: bool) -> Option<Dir> {
    let drawn_box = tables
        .reps
        .iter()
        .any(|r| r.id == pin.rep && r.black_box.is_some());
    (forms && drawn_box).then_some(pin.dir).flatten()
}

/// Whether the page point `c` lies on a junction of `tables` or strictly inside a connection's polyline: on one of its
/// segments, a bend included, but at neither of its ends. As the Wire tool's `resolve_target` looks, after
/// the connection points: the junctions, then the segments.
fn on_wire(tables: &PageTables, c: (i64, i64)) -> bool {
    if tables.junctions.iter().any(|j| j.at == c) {
        return true;
    }
    tables.connections.iter().any(|w| inside_polyline(&w.polyline, c))
}

/// Whether `c` lies on the polyline `line` but at neither of its ends: on a segment or at a bend.
fn inside_polyline(line: &[(i64, i64)], c: (i64, i64)) -> bool {
    let (Some(first), Some(last)) = (line.first(), line.last()) else {
        return false;
    };
    c != *first && c != *last && line.windows(2).any(|s| on_segment(s[0], s[1], c))
}

/// Whether `p` lies on the segment from `a` to `b`, its ends included (exact, in `i128`).
fn on_segment(a: (i64, i64), b: (i64, i64), p: (i64, i64)) -> bool {
    let w = |v: i64| i128::from(v);
    let cross = (w(b.0) - w(a.0)) * (w(p.1) - w(a.1)) - (w(b.1) - w(a.1)) * (w(p.0) - w(a.0));
    cross == 0 && (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0) && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1)
}

/// The project's interruption points, as the IP tool's proposal reads them: the name of every one, and those
/// with a source role: EW-CORE-052 counts the source points of a name across the whole project, so a proposal
/// that reads only the page's tables can offer a second source. External connection points never pair and are left
/// out of the sources.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ProjectIps {
    /// (name, page) of every source point (direction `source`), star sources included.
    sources: BTreeSet<(String, Uuid)>,
    /// The name of every interruption point of the project, of any direction, external connection points included.
    names: BTreeSet<String>,
    /// The name of every target point (direction `target`), external connection points left out.
    targets: BTreeSet<String>,
}

impl ProjectIps {
    /// Notes a source point named `name` on the page `page`.
    pub fn add_source(&mut self, name: &str, page: Uuid) {
        self.sources.insert((name.to_owned(), page));
    }

    /// Notes an interruption point named `name` (an automatic name never takes it).
    pub fn add_name(&mut self, name: &str) {
        self.names.insert(name.to_owned());
    }

    /// Notes a target point named `name` (not an external connection point, which never pairs).
    pub fn add_target(&mut self, name: &str) {
        self.targets.insert(name.to_owned());
    }

    /// A name whose point waits for a partner of direction `want`: for a source a target without a source, for a
    /// target a source without a target; `prefer` first when it waits, then in name order. `None` when no point waits
    /// (the tool offered IP-3 where the source of IP-1 was wanted).
    pub fn waiting(&self, prefer: &str, want: IpDir) -> Option<String> {
        let open: Vec<&String> = match want {
            IpDir::Source => self.targets.iter().filter(|n| !self.has_source(n)).collect(),
            IpDir::Target => self
                .sources
                .iter()
                .map(|(n, _)| n)
                .filter(|n| !self.targets.contains(*n))
                .collect(),
            IpDir::Undirected => Vec::new(),
        };
        open.iter()
            .find(|n| **n == prefer)
            .or_else(|| open.first())
            .map(|n| (*n).clone())
    }

    /// `base`, or the first name of its series ([`next_in_series`]) that no interruption point of the project and none
    /// of the page of `tables` has: an automatic name is free, so it never joins two points.
    pub fn free_name(&self, base: &str, tables: &PageTables) -> String {
        let used = |n: &str| {
            self.names.contains(n)
                || tables
                    .reps
                    .iter()
                    .any(|r| r.ip.as_ref().is_some_and(|ip| ip.name == n))
        };
        let mut name = base.to_owned();
        // Bounded: each step passes a name that an interruption point of the project or the page has.
        for _ in 0..=self.names.len() + tables.reps.len() {
            if !used(&name) {
                break;
            }
            name = next_in_series(&name);
        }
        name
    }

    /// The pages on which a source point named `name` stands.
    pub fn source_pages(&self, name: &str) -> Vec<Uuid> {
        self.sources
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, p)| *p)
            .collect()
    }

    /// Whether a source point named `name` stands anywhere in the project.
    pub fn has_source(&self, name: &str) -> bool {
        self.sources.iter().any(|(n, _)| n == name)
    }
}

/// The name and direction the end of a wire ended in an interruption point (the Wire tool's P) gets from the proposal
/// `base`: `auto` is the direction the page's quarters or the memory give at the end. With `typed` the name is the
/// user's, unchanged, and a `source` whose name has a source in the project already becomes `target` with that name
/// (the first point of a name is its source, the next ones its targets, on the same page too), and a `target` whose
/// name has points but no source becomes its `source`: the end offers the partner a lone point lacks, never a second
/// point of its direction. Only a name the user gives joins two points. Otherwise the point keeps `auto` and takes the
/// first name of the series that no interruption point of the project has ([`ProjectIps::free_name`]), read from the
/// model at the moment of naming, so a reopen, an undo or a paste never repeats a name.
pub fn propose(
    base: &str,
    typed: bool,
    auto: IpDir,
    project: &ProjectIps,
    tables: &PageTables,
) -> (String, IpDir) {
    if !typed {
        return (project.free_name(base, tables), auto);
    }
    let direction = match auto {
        IpDir::Source if project.has_source(base) => IpDir::Target,
        IpDir::Target if project.names.contains(base) && !project.has_source(base) => IpDir::Source,
        _ => auto,
    };
    (base.to_owned(), direction)
}

/// The direction of an interruption point at `p` by its place in the drawing area `area` (page nm): `source` in the
/// right quarter, `target` in the left quarter, then `source` in the bottom quarter and `target` in the top quarter;
/// `None` in the middle.
pub fn quarter_direction(p: (i64, i64), area: [i64; 4]) -> Option<IpDir> {
    let (x0, y0, x1, y1) = (
        i128::from(area[0]),
        i128::from(area[1]),
        i128::from(area[2]),
        i128::from(area[3]),
    );
    let (x, y) = (i128::from(p.0), i128::from(p.1));
    let (w, h) = (x1 - x0, y1 - y0);
    if w > 0 && 4 * (x1 - x) < w {
        Some(IpDir::Source)
    } else if w > 0 && 4 * (x - x0) < w {
        Some(IpDir::Target)
    } else if h > 0 && 4 * (y1 - y) < h {
        Some(IpDir::Source)
    } else if h > 0 && 4 * (y - y0) < h {
        Some(IpDir::Target)
    } else {
        None
    }
}

/// The page's drawing area in page nm: from the first to the last cell of the frame grid (found by stepping from the
/// sheet's edges along its middle lines, a quarter of a cell at a time); `None` without a frame grid.
pub fn drawing_area(page: &CanvasPage) -> Option<[i64; 4]> {
    let cells = page.cells.as_ref()?;
    let (w, h) = page.sheet;
    let mid = (w / 2, h / 2);
    let (cw, ch) = cells.pitch_nm();
    let (sx, sy) = ((cw / 4).max(1), (ch / 4).max(1));
    let probe = |mut p: (i64, i64), step: (i64, i64)| -> Option<[i64; 4]> {
        while (0..=w).contains(&p.0) && (0..=h).contains(&p.1) {
            if let Some(c) = cells.cell_at(p) {
                return cells.cell_rect(&c);
            }
            p = (p.0 + step.0, p.1 + step.1);
        }
        None
    };
    let left = probe((0, mid.1), (sx, 0))?[0];
    let right = probe((w, mid.1), (-sx, 0))?[2];
    let top = probe((mid.0, 0), (0, sy))?[1];
    let bottom = probe((mid.0, h), (0, -sy))?[3];
    let a = page.snapper.sheet_to_page((left, top));
    let b = page.snapper.sheet_to_page((right, bottom));
    Some([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)])
}

/// `pos` moved by whole grid steps so that the outline `outline` (points relative to `pos`) at it stands inside the
/// frame's drawing area `area` (page nm, [`drawing_area`]); unmoved on a page without a frame grid. `Err` with the
/// outline's and the area's width and height (nm) when the outline is wider or higher than the area.
pub(super) fn fit_in_area(
    area: Option<[i64; 4]>,
    grid: PageGridMap,
    pos: (i64, i64),
    outline: &[(i64, i64)],
) -> Result<(i64, i64), [i64; 4]> {
    let (Some(area), Some(&first)) = (area, outline.first()) else {
        return Ok(pos);
    };
    let (lo, hi) = outline.iter().fold((first, first), |(lo, hi), p| {
        ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1)))
    });
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    let (aw, ah) = (area[2] - area[0], area[3] - area[1]);
    if w > aw || h > ah {
        return Err([w, h, aw, ah]);
    }
    // The coordinate `p` moved by whole grid steps until the outline's edges `lo`, `hi` (relative to it) stand inside
    // `min … max`.
    let inward = |p: i64, lo: i64, hi: i64, min: i64, max: i64| -> i64 {
        let base = grid.index(p);
        let mut k = 0;
        while p + lo < min && grid.coord(base + k) + lo < min && k < 100_000 {
            k += 1;
        }
        while p + hi > max && grid.coord(base + k) + hi > max && k > -100_000 {
            k -= 1;
        }
        if k == 0 { p } else { grid.coord(base + k) }
    };
    Ok((
        inward(pos.0, lo.0, hi.0, area[0], area[2]),
        inward(pos.1, lo.1, hi.1, area[1], area[3]),
    ))
}

/// The one rule of a thing placed by one click (a box, a terminal, a device from the browser, an interruption point, the
/// supply marks): `pos` moved by whole grid steps so that the outline `outline` (points relative to `pos`, page nm)
/// stands inside the drawing area of `page` ([`fit_in_area`]), else the refusal of an outline larger than the area,
/// with its words ([`too_large`]).
pub(super) fn fit_on_page(
    page: &CanvasPage,
    pos: (i64, i64),
    outline: &[(i64, i64)],
) -> Result<(i64, i64), ToolOutput> {
    fit_in_area(
        drawing_area(page),
        PageGridMap::new(page.tables.grid),
        pos,
        outline,
    )
    .map_err(too_large)
}

/// The refusal of a thing larger than the page's drawing area, with both sizes in whole millimetres
/// (`reason-box-too-large`; the sizes as [`fit_in_area`] gives them).
fn too_large(sizes: [i64; 4]) -> ToolOutput {
    let mm = |nm: i64| ((nm + 500_000) / 1_000_000).to_string();
    let [w, h, aw, ah] = sizes.map(mm);
    let words = crate::strings::format(key!("reason-box-too-large"), &[&w, &h, &aw, &ah]);
    ToolOutput::RefusedWith(key!("reason-box-too-large"), words)
}

/// The words of a placement that a click at a point would put past the page's drawing area, where moving it inside
/// would undo what the click chose (a pin it joins, the next place along its strip): refused, the tool stays armed.
pub(super) fn outside_area() -> ToolOutput {
    ToolOutput::Refused(key!("reason-outside-area"))
}

/// The words a tool whose host asks before the click ([`IpTool::refusal`], the Supply tool's) refuses a placement
/// with whose outline `outline` (relative to `pos`, page nm) would not stand inside the drawing area of `page` where
/// the click puts it ([`fit_on_page`]); `None` where it stands inside.
pub(super) fn outside_words(page: &CanvasPage, pos: (i64, i64), outline: &[(i64, i64)]) -> Option<String> {
    match fit_on_page(page, pos, outline) {
        Ok(inside) if inside == pos => None,
        Ok(_) => Some(crate::strings::text(key!("reason-outside-area")).to_owned()),
        Err(ToolOutput::RefusedWith(_, words)) => Some(words),
        Err(_) => Some(crate::strings::text(key!("reason-box-too-large")).to_owned()),
    }
}

/// The derived potential of the first CP of the page (in ID order) that lies exactly at `at`.
pub fn potential_at(tables: &PageTables, at: (i64, i64)) -> Option<TablePotential> {
    tables
        .cps
        .iter()
        .filter(|c| c.at == at)
        .find_map(|c| c.potential.clone())
}

/// The base of a name proposal, in the IP tool and the Wire tool's P alike: the potential's name when
/// it is given (by a definition, a source interruption point or the supply), else the last name placed, else the
/// potential's fallback name (`-101F1:2`), else `IP`. So a point dropped on a pin whose potential has only a fallback
/// name proposes the next of the name just placed, not the pin's.
pub fn proposal_base(potential: Option<TablePotential>, last_name: Option<&str>) -> String {
    match potential {
        Some(p) if !p.fallback => p.name,
        fallback => last_name
            .map(str::to_owned)
            .or_else(|| fallback.map(|p| p.name))
            .unwrap_or_else(|| "IP".to_owned()),
    }
}

/// The derived potential at a Wire tool's start: a CP's own; for a junction or a point on a wire, the first
/// potential of a CP at an end of the connections there (connections in ID order).
pub fn potential_of_end(tables: &PageTables, end: &WireTarget) -> Option<TablePotential> {
    let of_end = |e: &TableEnd| match e {
        TableEnd::Cp { function, idx } => tables
            .cps
            .iter()
            .find(|c| c.function == *function && c.idx == *idx)
            .and_then(|c| c.potential.clone()),
        TableEnd::Junction { .. } => None,
    };
    match end {
        WireTarget::Cp { function, idx, .. } => of_end(&TableEnd::Cp {
            function: function.0,
            idx: *idx,
        }),
        WireTarget::Junction { id, .. } => tables
            .connections
            .iter()
            .filter(|c| {
                [&c.a, &c.b]
                    .into_iter()
                    .any(|e| matches!(e, TableEnd::Junction { id: j } if *j == id.0))
            })
            .find_map(|c| of_end(&c.a).or_else(|| of_end(&c.b))),
        WireTarget::Segment { connection, .. } => tables
            .connections
            .iter()
            .find(|c| c.id == connection.0)
            .and_then(|c| of_end(&c.a).or_else(|| of_end(&c.b))),
        WireTarget::Grid { .. } => None,
    }
}

/// An external reference the IP tool places an external connection point for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IpExternal {
    /// The external reference's ID text.
    pub id: String,
    /// Its printed text (`JE-N1000-03:L`).
    pub label: String,
}

/// A symbol's outline paths, shared with the overlay.
type Outline = Arc<[Vec<(i64, i64)>]>;

/// The IP tool.
#[derive(Clone, Debug)]
pub struct IpTool {
    shape: Arc<SymbolShape>,
    outline: Arc<[Vec<(i64, i64)>]>,
    orient: u8,
    /// EW's target form with its outline, while `shape` is EW's source form: a target point is drawn
    /// with it, and neither form is turned.
    target: Option<(Arc<SymbolShape>, Outline)>,
    /// The snapped insertion point: (sheet nm, page nm).
    at: Option<((i64, i64), (i64, i64))>,
    typed: Option<String>,
    /// The direction the next click places (a star places a source; see the module text).
    direction: IpDir,
    /// Whether the direction is the start rule's, no person having chosen one since: a name typed starts it again.
    by_rule: bool,
    star: bool,
    external: Option<IpExternal>,
    memory: IpMemory,
    /// The name and direction of the command handed to the host, until it reports the commit.
    pending: Option<(String, IpDir)>,
    /// The name the last overlay showed (the ghost's).
    shown: String,
    /// The direction the last overlay showed (the ghost's; D goes on from it).
    shown_dir: IpDir,
    /// The project's source points and the revision they were read at.
    project: ProjectIps,
    project_rev: Option<u64>,
    /// The library documents the placement embeds (`ip.place`'s `copies`); the host sends only those the
    /// project lacks.
    copies: Vec<Value>,
    /// Alt held on the last pointer move or press: a drop on a pin places the point without connecting.
    suppressed: bool,
    /// The pin the last overlay's click would connect to, in words (the ghost's `connects`).
    shown_connects: Option<String>,
    /// The base of the proposal the last overlay showed, when it is taken and the name differs from it.
    shown_taken: Option<String>,
    /// The pin without a wire the last overlay's point stands beside without joining it, in words.
    shown_beside: Option<String>,
    /// Where the last overlay's point stands (page nm): the insertion point, or off a box's side
    /// ([`IpTool::stand_off`]).
    shown_at: Option<(i64, i64)>,
}

/// What a click does with the ghost's CP where it is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum DropOn {
    /// A free grid point, or Alt held: `ip.place`.
    Free,
    /// The pin of the page at the ghost's CP (the first in the page tables' order): `connection.draw_to_ip`.
    Pin(TableCp),
    /// Refused, with the words the host shows.
    Refused(String),
}

impl IpTool {
    /// The tool floating the interruption-point symbol `shape`, with the host's memory and the project's interruption
    /// points read at the model revision `rev`; its direction starts by the rule of the module text.
    pub fn new(shape: Arc<SymbolShape>, memory: IpMemory, project: ProjectIps, rev: Option<u64>) -> IpTool {
        let outline: Arc<[Vec<(i64, i64)>]> = shape.outline.clone().into();
        let mut tool = IpTool {
            shape,
            outline,
            orient: 0,
            target: None,
            at: None,
            typed: memory.typed.clone(),
            direction: IpDir::Source,
            by_rule: true,
            star: false,
            external: None,
            memory,
            pending: None,
            shown: String::new(),
            shown_dir: IpDir::default(),
            project,
            project_rev: rev,
            copies: Vec::new(),
            suppressed: false,
            shown_connects: None,
            shown_taken: None,
            shown_beside: None,
            shown_at: None,
        };
        tool.follow_typed();
        tool
    }

    /// The direction's start (the module text's rule, at the tool's start and when a name is typed while no direction
    /// is chosen): `target` where the typed name has its source already (a name has one source), else `source`.
    fn follow_typed(&mut self) {
        if !self.by_rule {
            return;
        }
        self.direction = if self.typed.as_ref().is_some_and(|n| self.project.has_source(n)) {
            IpDir::Target
        } else {
            IpDir::Source
        };
    }

    /// The tool with the library documents its placements embed (`ip.place`'s `copies`).
    pub fn with_copies(mut self, copies: Vec<Value>) -> IpTool {
        self.copies = copies;
        self
    }

    /// The tool holding EW's two forms: its shape is the source form, `target` the target form; a point
    /// is drawn with its direction's form and never turned.
    pub fn with_target(mut self, target: Option<Arc<SymbolShape>>) -> IpTool {
        self.target = target.map(|t| {
            let outline: Outline = t.outline.clone().into();
            (t, outline)
        });
        self
    }

    /// Whether the tool draws EW's two forms (no external reference set, which has a symbol of its own).
    fn forms(&self) -> bool {
        self.target.is_some() && self.external.is_none()
    }

    /// The shape, outline and orientation a point of direction `d` is drawn with: EW's target form for a target while
    /// the tool holds EW's forms (unturned), else the tool's shape as turned.
    fn drawn(&self, d: IpDir) -> (&Arc<SymbolShape>, &Outline, u8) {
        match &self.target {
            Some((shape, outline)) if self.external.is_none() && d == IpDir::Target => (shape, outline, 0),
            Some(_) if self.external.is_none() => (&self.shape, &self.outline, 0),
            _ => (&self.shape, &self.outline, self.orient),
        }
    }

    /// Replaces the library documents the placements embed (the symbol changed with the external reference).
    pub fn set_copies(&mut self, copies: Vec<Value>) {
        self.copies = copies;
    }

    /// Sets the project's source points read at the model revision `rev` (the host reads them again when the
    /// revision changes).
    pub fn set_project(&mut self, project: ProjectIps, rev: Option<u64>) {
        self.project = project;
        self.project_rev = rev;
    }

    /// The model revision the project's source points were read at.
    pub fn project_rev(&self) -> Option<u64> {
        self.project_rev
    }

    /// The memory of the last committed name and direction.
    pub fn memory(&self) -> &IpMemory {
        &self.memory
    }

    /// The external reference, while set.
    pub fn external(&self) -> Option<&IpExternal> {
        self.external.as_ref()
    }

    /// The floating symbol's shape.
    pub fn shape(&self) -> &Arc<SymbolShape> {
        &self.shape
    }

    /// Sets or clears the external reference with the symbol it is drawn with (the external arrow, or the IP symbol
    /// again); the star is cleared.
    pub fn set_external(
        &mut self,
        external: Option<IpExternal>,
        shape: Arc<SymbolShape>,
        cx: &ToolCx<'_>,
    ) -> Overlay {
        self.external = external;
        self.outline = shape.outline.clone().into();
        self.shape = shape;
        self.star = false;
        self.refresh(cx)
    }

    /// Sets the direction (`tool.ip_direction {direction}`, the headless form of D); a direction other than source
    /// clears the star, as D does (a star source is a source point).
    pub fn choose_direction(&mut self, direction: IpDir, cx: &ToolCx<'_>) -> Overlay {
        if direction != IpDir::Source {
            self.star = false;
        }
        self.direction = direction;
        self.by_rule = false;
        self.refresh(cx)
    }

    /// Replaces the shape of the same symbol read at a new revision.
    pub fn replace_shape(&mut self, shape: Arc<SymbolShape>) {
        self.outline = shape.outline.clone().into();
        self.shape = shape;
    }

    /// The ghost CP's page point at the insertion point `pos` on the page of `tables` ([`pin_point`]).
    fn cp_at(&self, pos: (i64, i64), tables: &PageTables) -> Option<(i64, i64)> {
        let (shape, _, orient) = self.drawn(self.shown_dir);
        let cp = shape.cps.first()?;
        let o = orient_point(orient, cp.at);
        Some(pin_point(tables, (pos.0 + o.0, pos.1 + o.1)))
    }

    /// The direction the next click places, wherever it lands: a star source is a source point and an external
    /// connection point a target (the tool's direction is kept for after them), else the tool's direction.
    fn placed_direction(&self) -> IpDir {
        if self.star {
            IpDir::Source
        } else if self.external.is_some() {
            IpDir::Target
        } else {
            self.direction
        }
    }

    /// The way `pin` leaves its drawn box, where it is a pin on a box's side and the tool draws EW's two forms, whose
    /// arrow is never turned (doc 06 §3.5); `None` for a pin of a symbol, or with a symbol the person turns.
    fn box_side(&self, cx: &ToolCx<'_>, pin: &TableCp) -> Option<Dir> {
        box_side(&cx.page.tables, pin, self.forms())
    }

    /// Where a point dropped on `pin` at the insertion point `pos` stands, and the route of its wire from the pin
    /// (empty: its connection point on the pin). On a pin of a box's lower side the point stands one grid step below
    /// the pin, on the upper side two steps above it (its cross-reference under the arrow needs the room), joined by
    /// a straight wire, so that its arrow never lies along the box's edge (doc 06 §3.5); elsewhere on the pin.
    fn stand_off(&self, cx: &ToolCx<'_>, pos: (i64, i64), pin: &TableCp) -> ((i64, i64), Vec<(i64, i64)>) {
        use ew_units::{Grid, Nm};
        let steps = match self.box_side(cx, pin) {
            Some(Dir::Down) => 1,
            Some(Dir::Up) => -2,
            _ => return (pos, Vec::new()),
        };
        let (n, d) = cx.page.tables.grid;
        let Some(grid) = u64::try_from(n)
            .ok()
            .zip(u64::try_from(d).ok())
            .and_then(|(n, d)| Grid::new(n, d).ok())
        else {
            return (pos, Vec::new());
        };
        let Some(y) = grid
            .snap(Nm(pin.at.1))
            .checked_add(steps)
            .and_then(|k| grid.at(k))
        else {
            return (pos, Vec::new());
        };
        let cp = (pin.at.0, y.0);
        ((pos.0, pos.1 + (cp.1 - pin.at.1)), vec![pin.at, cp])
    }

    /// The insertion point (sheet nm, page nm) for the pointer at the sheet point `at`: the grid point under it,
    /// or, unless `alt` is held, the point that puts the ghost's CP on a connection point within the catch distance
    /// of the pointer ([`super::snap::Snapper::snap_cp`], the Wire tool's), so that a point dropped beside a pin
    /// joins it (marks dropped a grid step beside a supply pin stood there unjoined).
    fn snapped(&self, at: (i64, i64), alt: bool, cx: &ToolCx<'_>) -> ((i64, i64), (i64, i64)) {
        let s = cx.snapper.snap_grid(at);
        let grid = (s.at_nm, s.page_nm);
        if alt {
            return grid;
        }
        let Some(pin) = cx.snapper.snap_cp(at, cx.points_per_nm) else {
            return grid;
        };
        // The CP's offset from the insertion point in the form of direction `d`.
        let offset = |d: IpDir| {
            let (shape, _, orient) = self.drawn(d);
            shape.cps.first().map(|c| orient_point(orient, c.at))
        };
        // On the grid, as every point is placed: a pin off the grid is joined only where the grid meets it.
        let place = |o: (i64, i64)| {
            let page = (pin.page_nm.0 - o.0, pin.page_nm.1 - o.1);
            let s = cx.snapper.snap_grid(cx.snapper.page_to_sheet(page));
            (s.at_nm, s.page_nm)
        };
        let Some(first) = offset(self.shown_dir).map(place) else {
            return grid;
        };
        // The direction the point takes there decides its form, and with it where its CP is.
        let direction = self.resolve(cx, Some(first.1)).1;
        if direction == self.shown_dir {
            return first;
        }
        offset(direction).map_or(first, place)
    }

    /// The pin without a wire nearest the ghost's CP at `pos`, within [`MARK_BESIDE_PIN_NM`] of it and not under it
    /// joined: the pin a point placed free stands beside, said when it is placed; in words.
    fn beside(&self, cx: &ToolCx<'_>, pos: (i64, i64)) -> Option<String> {
        let tables = &cx.page.tables;
        let c = self.cp_at(pos, tables)?;
        let ip_reps: BTreeSet<Uuid> = tables
            .reps
            .iter()
            .filter(|r| r.ip.is_some())
            .map(|r| r.id)
            .collect();
        tables
            .cps
            .iter()
            .filter(|x| x.connections.is_empty() && !ip_reps.contains(&x.rep))
            .map(|x| ((x.at.0 - c.0).abs().max((x.at.1 - c.1).abs()), x))
            .filter(|(d, _)| *d <= MARK_BESIDE_PIN_NM)
            .min_by_key(|(d, x)| (*d, x.label.clone()))
            .map(|(_, x)| crate::describe::pin_in_sentence(&x.label))
    }

    /// The name and direction at the insertion point `pos` ([`propose`]).
    fn resolve(&self, cx: &ToolCx<'_>, pos: Option<(i64, i64)>) -> (String, IpDir) {
        let (name, direction, _) = self.proposal(cx, pos);
        (name, direction)
    }

    /// The name and direction at the insertion point `pos` ([`propose`]), and the base the proposal started from when
    /// it is taken, so that the name differs from it; `None` for a typed name or a free base.
    fn proposal(&self, cx: &ToolCx<'_>, pos: Option<(i64, i64)>) -> (String, IpDir, Option<String>) {
        let direction = self.placed_direction();
        let tables = &cx.page.tables;
        // A typed name is the user's: the series rule never changes it (a second target of a star source shares the
        // name on purpose).
        if let Some(typed) = &self.typed {
            return (typed.clone(), direction, None);
        }
        // An external connection point proposes its own name, never the last interruption point's.
        let base = if self.external.is_some() {
            "IP".to_owned()
        } else {
            let potential = pos
                .and_then(|p| self.cp_at(p, tables))
                .and_then(|c| potential_at(tables, c));
            proposal_base(potential, self.memory.last_name.as_deref())
        };
        // A point that waits for a partner of the tool's direction is offered first: its name; a new name only when
        // none waits.
        if self.external.is_none() && !self.star {
            if let Some(name) = self.project.waiting(&base, direction) {
                return (name, direction, None);
            }
            // A target of a name that has its source is one more place that source feeds.
            if direction == IpDir::Target && self.project.has_source(&base) {
                return (base, direction, None);
            }
        }
        let name = self.project.free_name(&base, tables);
        let taken = (name != base).then_some(base);
        (name, direction, taken)
    }

    /// The sentence the HUD and the placement toast say when the proposal is not its base's name:
    /// "0V is taken, so this point is 0V-1."; `None` when the point takes its base's name or a typed one.
    pub fn taken_note(&self) -> Option<String> {
        self.shown_taken
            .as_ref()
            .map(|base| crate::strings::format(key!("hud-ip-taken"), &[base, &self.shown]))
    }

    /// What a click at the insertion point `pos` does with the ghost's CP: on the CP of an interruption
    /// point of the page it is refused (16a P10: no point stacked on another), Alt or not; on another CP (a pin, free or
    /// wired) it connects unless Alt is held, an external connection point too; elsewhere it places
    /// the point free.
    fn drop_on(&self, cx: &ToolCx<'_>, pos: (i64, i64)) -> DropOn {
        let Some(c) = self.cp_at(pos, &cx.page.tables) else {
            return DropOn::Free;
        };
        let tables = &cx.page.tables;
        // A pin always wins, without the room rule below: the pin decides where its mark stands (the second
        // mark of a power supply's two pins, a grid step apart, was refused, and Alt then placed it unjoined).
        let target = || self.resolve(cx, Some(pos)).1 == IpDir::Target;
        if let Some(drop) = drop_on_cp(tables, c, self.forms(), self.suppressed, target) {
            return drop;
        }
        // Without a pin, a point on a junction or strictly inside a wire would sit on it without joining it, so it is
        // refused. A wire's bare end is no wire's inside: the point places free.
        if on_wire(tables, c) {
            return DropOn::Refused(crate::strings::text(key!("notice-ip-on-wire")).to_owned());
        }
        // Room for the texts: a point prints its name above its arrow and its reference below, so a point placed in
        // another's footprint prints over it, and a click on the arrow then follows the reference lying on it. The
        // refusal says how far apart the two must stand; Alt places it anyway.
        if self.suppressed {
            return DropOn::Free;
        }
        let (name, direction) = self.resolve(cx, Some(pos));
        let footprint =
            |p: (i64, i64)| ip_footprint(cx.snapper.page_to_sheet(p), direction == IpDir::Target, &name);
        let here = footprint(pos);
        let crowded = tables.reps.iter().find_map(|r| {
            let ip = r.ip.as_ref()?;
            let there = ip_footprint(
                cx.snapper.page_to_sheet(r.pos),
                r.symbol_key.contains("ip-target"),
                &ip.name,
            );
            footprints_meet(&here, &there).then(|| (ip.name.clone(), r.pos, there))
        });
        let Some((other, at, there)) = crowded else {
            return DropOn::Free;
        };
        // The grid steps straight above or below the other point at which the two clear each other.
        let step = cx.snapper.page_of_index(1) - cx.snapper.page_of_index(0);
        let steps = (1..=12)
            .find(|k| {
                [1, -1]
                    .iter()
                    .all(|s| !footprints_meet(&footprint((at.0, at.1 + s * k * step)), &there))
            })
            .unwrap_or(12);
        DropOn::Refused(crate::strings::format(
            key!("notice-ip-too-close"),
            &[&other, &steps.to_string(), &crate::canvas::mm1(steps * step)],
        ))
    }

    /// The words of the refusal of a click at the press point `at` (sheet nm, and whether Alt is held; `None` for Enter
    /// at the current point),
    /// with the overlay there (the ghost stays); `None` when the click commits. The host asks before it sends the
    /// click.
    pub fn refusal(&mut self, at: Option<((i64, i64), bool)>, cx: &ToolCx<'_>) -> Option<(String, Overlay)> {
        if let Some((at, alt)) = at {
            self.at = Some(self.snapped(at, alt, cx));
            // The press's own Alt decides, as it does for the commit that follows.
            self.suppressed = alt;
        }
        let (_, pos) = self.at?;
        // The point and its connection point stand inside the page's drawing area, as everything placed by one click.
        let cp = self
            .cp_at(pos, &cx.page.tables)
            .map_or((0, 0), |c| (c.0 - pos.0, c.1 - pos.1));
        let text = match self.drop_on(cx, pos) {
            DropOn::Refused(text) => text,
            DropOn::Free | DropOn::Pin(_) => outside_words(cx.page, pos, &[(0, 0), cp])?,
        };
        Some((text, self.refresh(cx)))
    }

    /// The command a click at the current point commits: `connection.draw_to_ip` from the pin under the ghost's CP
    /// with an empty route (the point standing off a box's upper or lower side, with the straight route to it,
    /// [`IpTool::stand_off`]), else `ip.place`; `None` before the first move or where the click is refused.
    fn command(&self, cx: &ToolCx<'_>) -> Option<(Box<AnyCommand>, String, IpDir)> {
        let (_, pos) = self.at?;
        let (name, direction) = self.resolve(cx, Some(pos));
        let page = cx.page.tables.page.to_string();
        let (shape, _, orient) = self.drawn(direction);
        let (symbol, orient) = (shape.copy.to_string(), orient2(orient));
        let (joined, mut params) = match self.drop_on(cx, pos) {
            DropOn::Refused(_) => return None,
            DropOn::Pin(pin) => {
                let (pos, route) = self.stand_off(cx, pos, &pin);
                let mut ip = json!({
                    "symbol": symbol,
                    "pos": [pos.0, pos.1],
                    "orient": orient,
                    "name": name,
                    "direction": direction.word(),
                });
                if self.star {
                    ip["star_source"] = Value::Bool(true);
                }
                // An external point on a pin is connected too, in the same one undo step.
                if let Some(e) = &self.external {
                    ip["external"] = Value::from(e.id.clone());
                }
                (
                    true,
                    json!({
                        "a": {"cp": {"function": pin.function.to_string(), "idx": pin.idx}},
                        "page": page,
                        "route": route.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(),
                        "ip": ip,
                    }),
                )
            }
            DropOn::Free => {
                let mut params = json!({
                    "page": page,
                    "symbol": symbol,
                    "pos": [pos.0, pos.1],
                    "orient": orient,
                    "name": name,
                    "direction": direction.word(),
                });
                if self.star {
                    params["star_source"] = Value::Bool(true);
                }
                if let Some(e) = &self.external {
                    params["external"] = Value::from(e.id.clone());
                }
                (false, params)
            }
        };
        if !self.copies.is_empty() {
            params["copies"] = Value::Array(self.copies.clone());
        }
        let cmd = Box::new(if joined {
            AnyCommand::named::<DrawToIp>(params)
        } else {
            AnyCommand::named::<PlaceIp>(params)
        });
        Some((cmd, name, direction))
    }

    /// The overlay at the current point; the ghost's name follows it.
    pub fn refresh(&mut self, cx: &ToolCx<'_>) -> Overlay {
        let pos = self.at.map(|(_, p)| p);
        let (name, direction, taken) = self.proposal(cx, pos);
        self.shown = name.clone();
        self.shown_dir = direction;
        self.shown_taken = taken;
        let drop = pos.map(|p| self.drop_on(cx, p));
        self.shown_beside = match (&drop, pos) {
            (Some(DropOn::Free), Some(p)) => self.beside(cx, p),
            _ => None,
        };
        // Off a box's upper or lower side the ghost stands where the point will, with its wire.
        let (stood, route) = match (&drop, pos) {
            (Some(DropOn::Pin(pin)), Some(p)) => self.stand_off(cx, p, pin),
            _ => (pos.unwrap_or_default(), Vec::new()),
        };
        self.shown_connects = match drop {
            Some(DropOn::Pin(pin)) => Some(crate::describe::pin_in_sentence(&pin.label)),
            _ => None,
        };
        let Some((sheet, _)) = self.at else {
            return Overlay::default();
        };
        let pos = stood;
        self.shown_at = Some(pos);
        let (_, outline, orient) = self.drawn(direction);
        let mut items = vec![OverlayItem::Paths {
            paths: Arc::clone(outline),
            transform: (orient, pos),
        }];
        if let [a, b] = route[..] {
            items.push(OverlayItem::Line {
                a: cx.snapper.page_to_sheet(a),
                b: cx.snapper.page_to_sheet(b),
                style: super::overlay::Style::dashed(super::overlay::Token::Ghost),
            });
        }
        if let Some(c) = self.cp_at(pos, &cx.page.tables) {
            items.push(OverlayItem::Marker {
                at: cx.snapper.page_to_sheet(c),
                kind: MarkerKind::Cp,
            });
        }
        items.push(OverlayItem::Label {
            at: sheet,
            // A starred point is labelled as its name's star source, which it is whatever its direction.
            text: if self.star {
                crate::strings::format(key!("ghost-ip-star"), &[&name])
            } else {
                format!("{name} {}", direction.word())
            },
            anchor: Anchor::Beside,
        });
        Overlay::new(items)
    }

    /// The ghost moved to the sheet point `at`: by the pointer, which catches a pin near it ([`IpTool::snapped`]), or
    /// by the grid cursor (`pointer` false), which stands on the grid point it names.
    fn moved(&mut self, at: (i64, i64), alt: bool, pointer: bool, cx: &ToolCx<'_>) -> ToolOutput {
        self.at = Some(self.snapped(at, alt || !pointer, cx));
        self.suppressed = alt;
        ToolOutput::Transient(self.refresh(cx))
    }

    fn commit(&mut self, cx: &ToolCx<'_>) -> ToolOutput {
        match self.command(cx) {
            Some((cmd, name, direction)) => {
                self.pending = Some((name, direction));
                ToolOutput::Commit(cmd)
            }
            None => ToolOutput::None,
        }
    }
}

impl Tool for IpTool {
    fn name(&self) -> &'static str {
        "ip"
    }

    fn state(&self) -> &'static str {
        "floating"
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        let turn = |t: &mut IpTool, rotate: u8, mirror: bool| {
            // EW's forms are never turned; D changes the direction and with it the form.
            if t.forms() {
                return ToolOutput::None;
            }
            t.orient = orient_then(t.orient, rotate, mirror);
            ToolOutput::Transient(t.refresh(cx))
        };
        match ev {
            // Alt on a pointer move holds for the hover and its dwell preview (`Dwell` carries no modifiers), as the
            // Place tool's does; a grid-cursor move releases it.
            CanvasEvent::PointerMove { at, mods } => self.moved(*at, mods.alt, true, cx),
            CanvasEvent::CursorMove { at } => self.moved(*at, false, false, cx),
            CanvasEvent::Key(ToolKey::RotateCw) => turn(self, 1, false),
            CanvasEvent::Key(ToolKey::RotateCcw) => turn(self, 3, false),
            CanvasEvent::Key(ToolKey::MirrorX) => turn(self, 0, true),
            CanvasEvent::Key(ToolKey::MirrorY) => turn(self, 2, true),
            CanvasEvent::Key(ToolKey::NextVariant) if !self.forms() => {
                self.orient = (self.orient + 1) % 8;
                ToolOutput::Transient(self.refresh(cx))
            }
            CanvasEvent::Key(ToolKey::ToggleDirection) => {
                // D goes on from the direction the next click places. On a starred point (a source) D clears the
                // star and steps on from source; the star stays off when D comes back to source.
                self.direction = self.placed_direction().next();
                self.by_rule = false;
                self.star = false;
                ToolOutput::Transient(self.refresh(cx))
            }
            CanvasEvent::Key(ToolKey::ToggleStar) => {
                if self.external.is_none() {
                    self.star = !self.star;
                }
                ToolOutput::Transient(self.refresh(cx))
            }
            CanvasEvent::Text(text) => {
                // An empty or blank text cancels the typed name: the next point takes its automatic name.
                let text = text.trim();
                self.typed = (!text.is_empty()).then(|| text.to_owned());
                self.memory.typed = self.typed.clone();
                if self.typed.is_some() {
                    self.follow_typed();
                }
                ToolOutput::Transient(self.refresh(cx))
            }
            CanvasEvent::Dwell { ms } if *ms >= super::PREVIEW_DWELL_MS => match self.command(cx) {
                Some((cmd, ..)) => ToolOutput::Preview(cmd),
                None => ToolOutput::None,
            },
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                let _ = self.moved(*at, mods.alt, true, cx);
                self.commit(cx)
            }
            CanvasEvent::Activate => self.commit(cx),
            _ => ToolOutput::None,
        }
    }

    fn follows(&self, cmd: &dyn super::DynCommand) -> super::Follows {
        let name = cmd.name();
        super::Follows {
            ip: Some(super::IpCommit {
                // The pin the point connects to, as its ghost named it before the commit.
                pin: match self.ghost() {
                    Some(super::Ghost::Ip { connects, .. }) if name == DrawToIp::NAME => connects,
                    _ => None,
                },
                // "0V is taken, so this point is 0V-1.", said again by the placement's toast.
                taken: matches!(name, PlaceIp::NAME | DrawToIp::NAME)
                    .then(|| self.proposal_note())
                    .flatten(),
                // A point placed beside a pin without joining it says so.
                beside: (name == PlaceIp::NAME).then(|| self.commit_note()).flatten(),
                free: name == PlaceIp::NAME,
            }),
            ..super::Follows::default()
        }
    }

    fn on_commit(&mut self, done: bool) {
        let pending = self.pending.take();
        if let (true, Some((name, direction))) = (done, pending) {
            // The name in the field stays until it is changed: after its source, for the target (the tool
            // renamed itself "L1-1" after the first "L1" and placed a second source), and after the pair is whole,
            // for further targets of the same source (the next clicks became "24V" and "24V-1" of nothing). A Target
            // stays until the person chooses another, the source still missing or not (a potential goes on at many
            // targets; marks turned source one after another and every one was placed as a source it did not mean);
            // a Source turns Target, since a name has one source (its next point is a target), and the card says so.
            if self.typed.is_some() && self.external.is_none() {
                if self.direction == IpDir::Source && direction == IpDir::Source {
                    self.direction = IpDir::Target;
                    self.by_rule = true;
                }
            } else {
                self.typed = None;
                self.memory.typed = None;
            }
            self.star = false;
            // An external connection point is not remembered: the next interruption point's proposal goes on from
            // the last one.
            if self.external.is_none() {
                self.memory.last_name = Some(name);
                self.memory.last_direction = direction;
            }
        }
    }

    fn status_hint(&self) -> super::Hint {
        if self.external.is_some() {
            super::Hint::new(key!("hint-ip-external"), &[super::ENTER, super::ESCAPE])
        } else {
            super::Hint::new(
                key!("hint-ip"),
                &[super::ENTER, "tool.ip_direction", super::ESCAPE],
            )
        }
    }

    fn proposal_note(&self) -> Option<String> {
        self.taken_note()
    }

    /// A point placed beside a pin without a wire, or on it with Alt, says that it does not join it.
    fn commit_note(&self) -> Option<String> {
        let pin = self.shown_beside.as_ref()?;
        Some(crate::strings::format(
            key!("toast-ip-beside-pin"),
            &[&self.shown, pin],
        ))
    }

    /// The point's part in its name, in a draughtsman's words (one source where the potential comes from, targets
    /// where it goes on): "next: a target, where 24V goes on (its source is drawn)", "next: the source, where 24V
    /// comes from (its targets wait for it)", and for one more target of a name nothing feeds yet that it still has no
    /// source and D makes this point the source.
    fn role_note(&self) -> Option<String> {
        if self.star || self.external.is_some() {
            return None;
        }
        let name = &self.shown;
        let lone_targets = self.project.targets.contains(name) && !self.project.has_source(name);
        let key = match self.shown_dir {
            IpDir::Target if self.project.has_source(name) => key!("hud-ip-next-target"),
            IpDir::Target if lone_targets => key!("hud-ip-next-target-lone"),
            IpDir::Source if lone_targets => key!("hud-ip-next-source"),
            _ => return None,
        };
        Some(crate::strings::format(key, &[name]))
    }

    fn ghost(&self) -> Option<Ghost> {
        // Where the last overlay stood the point: off a box's side it is not the insertion point under the pointer.
        let pos = self.at.and(self.shown_at);
        Some(Ghost::Ip {
            name: self.shown.clone(),
            // The direction the next click places, which the tool options card shows.
            direction: self.placed_direction().word(),
            star: self.star,
            at_nm: pos,
            external: self.external.as_ref().map(|e| e.label.clone()),
            connects: self.shown_connects.clone(),
        })
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A point strictly inside a wire (on a segment, at a bend, on a slanted segment) is on it; its
    /// ends, a point beside it and a point past its end are not.
    #[test]
    fn a_point_inside_a_wire_is_on_it_its_ends_are_not() {
        let line = [(0, 0), (100, 0), (100, 50), (200, 150)];
        assert!(inside_polyline(&line, (40, 0)), "on a segment");
        assert!(inside_polyline(&line, (100, 0)), "at a bend");
        assert!(inside_polyline(&line, (150, 100)), "on a slanted segment");
        assert!(!inside_polyline(&line, (0, 0)), "the first end");
        assert!(!inside_polyline(&line, (200, 150)), "the last end");
        assert!(!inside_polyline(&line, (40, 1)), "beside it");
        assert!(!inside_polyline(&line, (-10, 0)), "past its end");
        assert!(!inside_polyline(&[], (0, 0)));
    }

    #[test]
    fn the_quarters_decide_the_direction_horizontally_first() {
        let area = [0, 0, 400, 200];
        assert_eq!(quarter_direction((390, 100), area), Some(IpDir::Source));
        assert_eq!(quarter_direction((10, 100), area), Some(IpDir::Target));
        assert_eq!(quarter_direction((200, 190), area), Some(IpDir::Source));
        assert_eq!(quarter_direction((200, 10), area), Some(IpDir::Target));
        // Top right: the right quarter wins.
        assert_eq!(quarter_direction((390, 10), area), Some(IpDir::Source));
        assert_eq!(quarter_direction((200, 100), area), None);
        assert_eq!(
            quarter_direction((300, 100), area),
            None,
            "the quarter's edge is outside"
        );
    }

    /// The proposal against the project's sources and the free name: a page `this` and another page `other`.
    #[test]
    fn the_proposal_reads_the_projects_sources() {
        let this = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let mut tables = crate::canvas::empty_tables("102");
        tables.page = this;
        let mut project = ProjectIps::default();
        project.add_source("0V", other);
        project.add_name("0V");
        let p = |base: &str, typed, auto, project: &ProjectIps| propose(base, typed, auto, project, &tables);
        // A source elsewhere does not lend its name to an automatic point; the series' next free name does.
        assert_eq!(
            p("0V", false, IpDir::Source, &project),
            ("0V-1".to_owned(), IpDir::Source)
        );
        // Typed: the name stays, and a source elsewhere makes the point its target.
        assert_eq!(
            p("0V", true, IpDir::Source, &project),
            ("0V".to_owned(), IpDir::Target)
        );
        // A target or an undirected point never takes the name of a point of another direction either.
        assert_eq!(
            p("0V", false, IpDir::Target, &project),
            ("0V-1".to_owned(), IpDir::Target)
        );
        assert_eq!(
            p("0V", false, IpDir::Undirected, &project),
            ("0V-1".to_owned(), IpDir::Undirected)
        );
        // Names taken on any page and in any direction are skipped.
        let mut here = ProjectIps::default();
        here.add_name("24V");
        here.add_name("24V-1");
        assert_eq!(
            p("24V", false, IpDir::Source, &here),
            ("24V-2".to_owned(), IpDir::Source)
        );
        // A free name: unchanged.
        assert_eq!(
            p("L", false, IpDir::Source, &project),
            ("L".to_owned(), IpDir::Source)
        );
        assert!(project.has_source("0V") && !project.has_source("L"));
        // A source on this page makes a typed point its target as well.
        let mut same = ProjectIps::default();
        same.add_source("L1", this);
        same.add_name("L1");
        assert_eq!(
            p("L1", true, IpDir::Source, &same),
            ("L1".to_owned(), IpDir::Target)
        );
    }

    #[test]
    fn d_cycles_the_three_directions() {
        assert_eq!(IpDir::Source.next(), IpDir::Target);
        assert_eq!(IpDir::Target.next(), IpDir::Source);
        assert_eq!(IpDir::Undirected.next(), IpDir::Source);
    }
}
