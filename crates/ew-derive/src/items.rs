// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page items and structure boxes, derived (doc 03 §5, §6; doc 08 §4.5).
//!
//! - **Structure-box containment** (FR-PRJ-020, FR-PRJ-019): [`RepStructureBox`] is the innermost structure box on a
//!   representation's page whose outline contains the representation's anchor point (the point `rep_anchor_cell`
//!   uses, [`anchor_point`]): an exact even-odd test in `i128` with the boundary inside ([`outline_contains`]);
//!   innermost by absolute shoelace area ([`outline_area2`]), ties by box ID. `structure_of(device)` takes the box's
//!   slot for an inherited aspect between its steps 1 and 3 ([`SlotSource::StructureBox`]); [`IpStructure`] is an
//!   interruption point's structure, its representation's box's slots over its page's, which the pairing scope and
//!   the cross-reference `{function}` and `{location}` tokens read.
//! - **Bound texts** (FR-SYM-024): a free text's `bind` names one of [`BINDABLE`]; it prints what the title block
//!   prints for that placeholder on its page (`title_block`'s resolver); `page.full_name` is the page's structure and
//!   folio, `=P01+J-E-2416/101` (FR-PAG-012), which the title block's binding set does not carry. A text of a symbol
//!   names it by `of`, moves with it and may bind one of [`SYMBOL_BINDABLE`]: its device's function text, or the tag
//!   of the strip whose terminal it draws, which the program then prints no more on that page ([`strips_named_on`]).
//! - **Marker modes** (FR-CON-024): `settings.extra.drawing.marker_mode` ([`MarkerMode`]); absent, a
//!   connection shows a marker when its `show_marker` is set and prints its explicit cross-section and colour (the
//!   as-built rule); in a mode, the mode selects the wires and the marker prints effective values (doc 08 §4.5). A
//!   connection a wire-marker item lists draws no marker of its own; the item draws the group whenever one of its
//!   connections would show a marker ([`group_marker`]).
//! - **Wire numbers on the page**: `settings.extra.drawing.wire_numbers`; on, the page prints the number of every
//!   wire once ([`connection_number`], [`connection_wire`], [`PageWireNumbers`]), on a stretch it runs through; a core
//!   prints none (its cable and core name it). A fluid line prints its tube's number (FR-FLU-011)
//!   whenever it has one, under the project's line-tag scheme or frozen, as the Fluid settings promise (the tubes of a
//!   project tagged by page and counter showed no tag on the page).
//! - **Group text** (FR-CON-039; doc 06 §3.6): the distinct effective cross-sections joined by `/`, then one colour
//!   code per connection, ordered as the wires stand under the mark's line (`ew_drafting::marks::crossing`: left to
//!   right on a level line, bottom to top on an upright line; uncrossed or unrouted wires after in stored list order):
//!   `2.5 BK BU`, `1.5 DBU DBU WH WH`.
//! - **Captions**: a structure box prints its caption and, with `external`, ` (<external>)` as the external
//!   cross-reference texts print it: `External Connection (+J-E-206 / JE-N1000-03)` ([`box_caption`]).
//! - **Stale entries**: a wire marker that lists a deleted connection or one of another page (a file of a build before
//!   part 4a): every function here ignores the entry.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;

use ew_rds::RdsSyntax;
use ew_schema::{
    Connection, ConnectionKind, Device, FreeText, Function, FunctionKind, Page, PageItem, PageItemKind,
    Representation, Slot, StructureBox,
};
use ew_units::{Angle2, Pt2};

use crate::pages::{PageOrder, PageRef, PageRefStructure};
use crate::query::{Policy, Query};
use crate::settings::DrawingSettingsQ;
use crate::structure::{
    PAGE_ASPECTS, PageStructure, ResolvedSlot, ResolvedStructure, SlotSource, resolved_slot, slot,
};
use crate::tag::DisplayedTag;
use crate::text::{colour_text, csa_text};
use crate::title_block::{TbValue, TitleBlockValues};
use crate::wire_props::{ConnWireProps, EffectiveProps};
use crate::{Q, anchor_point};

/// The names a free text may bind to, in this order.
pub const BINDABLE: [&str; 6] = [
    "project.description",
    "project.document_title",
    "project.drawing_id",
    "page.title",
    "page.folio",
    "page.full_name",
];

// -------------------------------------------------------------------------------------------------------------
// Geometry

/// Whether `p` lies inside the polygon `outline` or on its boundary: an exact even-odd test in `i128` (no float).
/// An outline of fewer than three vertices contains only the points of its segments.
pub fn outline_contains(outline: &[Pt2], p: Pt2) -> bool {
    let n = outline.len();
    if n == 0 {
        return false;
    }
    let (px, py) = (i128::from(p.x.0), i128::from(p.y.0));
    let mut inside = false;
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        let (ax, ay) = (i128::from(a.x.0), i128::from(a.y.0));
        let (bx, by) = (i128::from(b.x.0), i128::from(b.y.0));
        // On the segment: collinear and within its bounding box.
        let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        if cross == 0 && px >= ax.min(bx) && px <= ax.max(bx) && py >= ay.min(by) && py <= ay.max(by) {
            return true;
        }
        // A horizontal ray to +x crosses the edge (half-open in y, so a vertex is counted once).
        if (ay > py) != (by > py) {
            // x of the crossing > px  ⇔  (px − ax)·(by − ay) < (py − ay)·(bx − ax), with the sign of (by − ay).
            let lhs = (px - ax) * (by - ay);
            let rhs = (py - ay) * (bx - ax);
            let right_of = if by > ay { lhs < rhs } else { lhs > rhs };
            if right_of {
                inside = !inside;
            }
        }
    }
    inside
}

/// Twice the absolute shoelace area of a polygon, exact.
pub fn outline_area2(outline: &[Pt2]) -> u128 {
    let n = outline.len();
    let mut sum: i128 = 0;
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        sum += i128::from(a.x.0) * i128::from(b.y.0) - i128::from(b.x.0) * i128::from(a.y.0);
    }
    sum.unsigned_abs()
}

// -------------------------------------------------------------------------------------------------------------
// Structure boxes

/// `rep_structure_box(rep)`: the innermost structure box on the representation's page whose outline contains the
/// representation's anchor point (innermost by absolute area, ties by box ID); `None` without one, for a missing
/// representation or one without an anchor point. Policy Memo.
#[derive(Debug)]
pub struct RepStructureBox;

impl Query for RepStructureBox {
    type Key = Id<Representation>;
    type Value = Option<Id<StructureBox>>;
    const FAMILY: &'static str = "rep_structure_box";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Representation>) -> Arc<Option<Id<StructureBox>>> {
        let Some(rep) = q.reps().get(*key) else {
            return Arc::new(None);
        };
        let page = rep.page;
        let mut ids: Vec<Id<StructureBox>> = q.idx().structure_boxes_by_page(page).collect();
        if ids.is_empty() {
            return Arc::new(None);
        }
        ids.sort();
        let Some(at) = anchor_point(q, *key) else {
            return Arc::new(None);
        };
        let boxes = q.structure_boxes();
        let best = ids
            .into_iter()
            .filter_map(|id| boxes.get(id).map(|b| (id, b)))
            .filter(|(_, b)| b.page == page && outline_contains(&b.outline, at))
            .min_by_key(|(id, b)| (outline_area2(&b.outline), *id))
            .map(|(id, _)| id);
        Arc::new(best)
    }
}

/// The structure box around a representation, as a record.
pub(crate) fn box_of_rep(q: &Q, rep: Id<Representation>) -> Option<Arc<StructureBox>> {
    let id = (*q.get::<RepStructureBox>(rep))?;
    q.structure_boxes().get(id).cloned()
}

/// What a structure box says about one aspect: `Some(Some(slot))` for a node, `Some(None)` for an explicit `none`,
/// `None` when the box leaves the aspect to the page (absent or a newer form).
pub(crate) fn box_slot(q: &Q, b: &StructureBox, aspect: ew_rds::Aspect) -> Option<Option<ResolvedSlot>> {
    match slot(&b.assigns, aspect) {
        Some(Slot::Node(n)) => Some(resolved_slot(q, *n, SlotSource::StructureBox)),
        Some(Slot::None) => Some(None),
        Some(Slot::Unknown(_)) | None => None,
    }
}

/// Whether a device of the structure `own` keeps it where the structure box `b` stands around it: each aspect the box
/// assigns is the device's, and its location is, where the box leaves it to the page, `page_keeps`.
pub fn box_keeps(q: &Q, b: &StructureBox, own: &ResolvedStructure, page_keeps: bool) -> bool {
    PAGE_ASPECTS.iter().all(|aspect| match box_slot(q, b, *aspect) {
        Some(says) => says.map(|s| s.node) == own.node(*aspect),
        None => *aspect != ew_rds::Aspect::Location || page_keeps,
    })
}

/// `ip_structure(function)`: the structure of an interruption-point function: its representation's structure
/// box's slots (a node, or `none`) over its page's structure, per aspect. Empty for a function that is not an
/// interruption point or has no representation. Policy Memo.
#[derive(Debug)]
pub struct IpStructure;

impl Query for IpStructure {
    type Key = Id<Function>;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "ip_structure";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Function>) -> Arc<ResolvedStructure> {
        let is_ip = q
            .functions()
            .get(*key)
            .is_some_and(|f| matches!(f.kind, FunctionKind::Ip(_)));
        if !is_ip {
            return Arc::new(ResolvedStructure::default());
        }
        let Some(rep) = q.idx().reps_of_function(*key).next() else {
            return Arc::new(ResolvedStructure::default());
        };
        let Some(page) = q.reps().get(rep).map(|r| r.page) else {
            return Arc::new(ResolvedStructure::default());
        };
        let mut out = (*q.get::<PageStructure>(page)).clone();
        if let Some(b) = box_of_rep(q, rep) {
            for aspect in PAGE_ASPECTS {
                match box_slot(q, &b, aspect) {
                    Some(Some(s)) => {
                        out.slots.insert(aspect, s);
                    }
                    Some(None) => {
                        out.slots.remove(&aspect);
                    }
                    None => {}
                }
            }
        }
        Arc::new(out)
    }
}

/// The structure the cross-reference texts read for a target or source: an interruption point's
/// [`IpStructure`], else the structure of the page.
pub(crate) fn structure_for(q: &Q, function: Option<Id<Function>>, page: Id<Page>) -> Arc<ResolvedStructure> {
    match function {
        Some(f)
            if q.functions()
                .get(f)
                .is_some_and(|f| matches!(f.kind, FunctionKind::Ip(_))) =>
        {
            q.get::<IpStructure>(f)
        }
        _ => q.get::<PageStructure>(page),
    }
}

/// The printed caption of a structure box: its caption text, and with `external` the external reference in
/// parentheses as the external cross-reference texts print it.
pub fn box_caption(q: &Q, b: &StructureBox) -> String {
    let mut out = b
        .caption
        .as_ref()
        .map(|c| crate::printed_text(q, c).to_owned())
        .unwrap_or_default();
    if let Some(e) = b.external {
        let ext = crate::xref::external_text(q, e);
        if !ext.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push('(');
            out.push_str(&ext);
            out.push(')');
        }
    }
    out
}

// -------------------------------------------------------------------------------------------------------------
// Texts

/// The names a text of a symbol (its `of`, doc 06 §3.8) may bind to, in this order: the symbol's device's function
/// text, and the tag of the strip whose terminal the symbol draws.
pub const SYMBOL_BINDABLE: [&str; 2] = ["device.function_text", "strip.tag"];

/// What a text of the symbol `rep` prints on `page` for `bind` (one of [`SYMBOL_BINDABLE`]): the function text of
/// the symbol's device, or the strip's tag as `page` prints it; `None` for another name, a symbol that is gone (an
/// older build deleted it and kept the text) and a symbol that draws no terminal for `strip.tag`.
pub fn symbol_bound_text(q: &Q, page: Id<Page>, rep: Id<Representation>, bind: &str) -> Option<String> {
    let device = q
        .reps()
        .get(rep)?
        .functions
        .first()
        .and_then(|f| q.functions().get(*f))?
        .device?;
    let d = q.devices().get(device)?;
    match bind {
        "device.function_text" => Some(crate::printed_text(q, &d.function_text).to_owned()),
        "strip.tag" => {
            let strip = d.aspects.terminal.as_ref()?.strip;
            Some(q.get::<DisplayedTag>((strip, page)).as_ref().clone())
        }
        _ => None,
    }
}

/// The strips whose tag a text of one of their terminals names on `page` (`strip.tag`): the program prints such a
/// strip's tag there no more (doc 06 §3.8, once per strip and page).
pub fn strips_named_on(q: &Q, page: Id<Page>) -> BTreeSet<Id<Device>> {
    let items = q.page_items();
    let mut out = BTreeSet::new();
    for id in q.idx().page_items_by_page(page) {
        let Some(PageItemKind::FreeText(t)) = items.get(id).map(|i| &i.kind) else {
            continue;
        };
        if t.bind.as_ref().is_none_or(|b| b.as_str() != "strip.tag") {
            continue;
        }
        let strip =
            t.of.and_then(|r| q.reps().get(r))
                .and_then(|r| r.functions.first().copied())
                .and_then(|f| q.functions().get(f))
                .and_then(|f| f.device)
                .and_then(|d| q.devices().get(d))
                .and_then(|d| d.aspects.terminal.as_ref().map(|t| t.strip));
        out.extend(strip);
    }
    out
}

/// What a bound free text prints on `page` for the bindable name `bind`: the title block's value of that
/// placeholder, or for `page.full_name` the page's structure and folio (`=P01+J-E-2416/101`); `None` for another
/// name or a page outside the page order.
pub fn bound_text(q: &Q, page: Id<Page>, bind: &str) -> Option<String> {
    let r = PageRef::Drawn(page);
    if bind == "page.full_name" {
        let order = q.get::<PageOrder>(());
        let folio = order.entry(r)?.folio.clone();
        let structure = q.get::<PageRefStructure>(r).render(&RdsSyntax::default());
        return Some(if structure.is_empty() {
            folio
        } else {
            format!("{structure}/{folio}")
        });
    }
    if !BINDABLE.contains(&bind) {
        return None;
    }
    let tb = q.get::<TitleBlockValues>(r);
    Some(match tb.get(bind)? {
        TbValue::Text(s) => s.clone(),
        TbValue::Ml(m) => crate::printed_text(q, m).to_owned(),
        TbValue::Tag { displayed, .. } => displayed.clone(),
        TbValue::Date(_) | TbValue::Asset(_) => return None,
    })
}

/// The printed text of a free text on `page`: its bound value (a symbol's for a symbol's name; empty when the binding
/// resolves to nothing), else its text in the language the project's pages print in.
pub fn free_text(q: &Q, page: Id<Page>, t: &FreeText) -> String {
    match (&t.bind, t.of) {
        (Some(b), Some(rep)) => symbol_bound_text(q, page, rep, b.as_str()).unwrap_or_default(),
        (Some(b), None) => bound_text(q, page, b.as_str()).unwrap_or_default(),
        (None, _) => crate::printed_text(q, &t.text).to_owned(),
    }
}

// -------------------------------------------------------------------------------------------------------------
// Wire markers

/// The marker mode of a project (FR-CON-024): which wires carry a marker. Absent (`None` in
/// [`DrawingSettings::marker_mode`](crate::DrawingSettings)) is the as-built rule (`show_marker`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MarkerMode {
    /// Every wire.
    All,
    /// A wire with an effective cross-section or colour set at levels 3 to 7, cores excepted.
    Deviations,
    /// A wire with a level-7 (explicit) cross-section or colour.
    Explicit,
    /// No marker.
    None,
}

impl MarkerMode {
    /// Every mode, in setting order.
    pub const ALL: [MarkerMode; 4] = [
        MarkerMode::All,
        MarkerMode::Deviations,
        MarkerMode::Explicit,
        MarkerMode::None,
    ];

    /// The setting's value: `all`, `deviations`, `explicit`, `none`.
    pub const fn name(self) -> &'static str {
        match self {
            MarkerMode::All => "all",
            MarkerMode::Deviations => "deviations",
            MarkerMode::Explicit => "explicit",
            MarkerMode::None => "none",
        }
    }

    /// The mode of a setting's value.
    pub fn from_name(name: &str) -> Option<MarkerMode> {
        MarkerMode::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// The as-built marker text of a connection: its explicit cross-section and colour, joined by a space.
pub fn explicit_marker_text(c: &Connection) -> String {
    let mut parts = Vec::new();
    if let Some(t) = c.overrides.csa.as_ref().and_then(csa_text) {
        parts.push(t);
    }
    if let Some(t) = c.overrides.colour.as_ref().map(colour_text) {
        parts.push(t);
    }
    parts.join(" ")
}

/// The effective properties of the (first) physical wire a connection belongs to; `None` for a connection that forms
/// no wire (a bridge, a bus line, an overview connection).
fn effective(q: &Q, c: Id<Connection>) -> Option<EffectiveProps> {
    q.get::<ConnWireProps>(c).first().map(|(_, e)| e.clone())
}

/// The effective marker text of a connection: its effective cross-section and colour, joined by a space.
pub fn effective_marker_text(q: &Q, c: Id<Connection>) -> String {
    let Some(e) = effective(q, c) else {
        return String::new();
    };
    let mut parts = Vec::new();
    if let Some(t) = e.csa.as_ref().and_then(|p| csa_text(&p.value)) {
        parts.push(t);
    }
    if let Some(t) = e.colour.as_ref().map(|p| colour_text(&p.value)) {
        parts.push(t);
    }
    parts.join(" ")
}

/// The project's marker mode (`None`: absent, the as-built rule).
pub fn marker_mode(q: &Q) -> Option<MarkerMode> {
    q.get::<DrawingSettingsQ>(()).marker_mode
}

/// Whether a connection would show a marker of its own in `mode` (`None`: the as-built `show_marker` rule). A wire
/// whose `show_marker` is set shows its marker in every mode but `None`, which draws no marker at all: the mode's
/// rule adds wires, it never takes the tick of one wire away (the tick did nothing in a mode, to the eye a dead
/// check box).
pub fn shows_marker(q: &Q, c: &Connection, mode: Option<MarkerMode>) -> bool {
    match mode {
        None => c.overrides.show_marker,
        Some(MarkerMode::None) => false,
        Some(_) if c.overrides.show_marker => true,
        Some(MarkerMode::Explicit) => c.overrides.csa.is_some() || c.overrides.colour.is_some(),
        Some(MarkerMode::All) => effective(q, c.id).is_some(),
        Some(MarkerMode::Deviations) => {
            if matches!(c.kind, ConnectionKind::Core(_)) {
                return false;
            }
            effective(q, c.id).is_some_and(|e| {
                let set = |level: u8| (3..=7).contains(&level);
                e.csa.as_ref().is_some_and(|p| set(p.level()))
                    || e.colour.as_ref().is_some_and(|p| set(p.level()))
            })
        }
    }
}

/// The marker text of a connection drawn on its own, or `None` when it shows no marker: with the mode absent the
/// as-built text of a connection whose `show_marker` is set (what the wire states itself; for a wire that states
/// neither a cross-section nor a colour, what it is, so that a ticked wire always prints a marker), in a mode the
/// effective text of a connection the mode selects; never for a connection a wire-marker item lists (`grouped`).
pub fn connection_marker(q: &Q, c: &Connection, grouped: bool) -> Option<String> {
    if grouped {
        return None;
    }
    let mode = marker_mode(q);
    if !shows_marker(q, c, mode) {
        return None;
    }
    let text = match mode {
        None => Some(explicit_marker_text(c))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| effective_marker_text(q, c.id)),
        Some(_) => effective_marker_text(q, c.id),
    };
    Some(crate::printed_measure(q, text))
}

/// The number a connection prints on the page: a fluid line's the number of its tube where it has one
/// ([`crate::tube_tag`]); else, with the project's `drawing.wire_numbers` on, the printed number of the wire it stands
/// for ([`PageWireNumbers`], or [`connection_wire`] for a connection without a page); `None` with the setting off, and
/// for a connection that forms no numbered wire (a cable's core, which its cable and core name; a bridge; a fluid line
/// without a tag).
pub fn connection_number(q: &Q, c: Id<Connection>) -> Option<String> {
    if let Some(line) = q.connections().get(c)
        && matches!(line.kind, ConnectionKind::Fluid(_))
    {
        return Some(crate::tube_tag(q, c)).filter(|t| !t.is_empty());
    }
    if !q.get::<DrawingSettingsQ>(()).wire_numbers {
        return None;
    }
    if let Some(page) = q.connections().get(c).and_then(|conn| conn.page) {
        return q.get::<PageWireNumbers>(page).get(&c).cloned();
    }
    let wire = connection_wire(q, c)?;
    q.get::<crate::WireNumbers>(())
        .number(wire)
        .map(|n| n.label.clone())
}

/// `page_wire_numbers(page)`: the printed wire number label of each electrical connection on `page`
/// (`drawing.wire_numbers` aside, read by [`connection_number`]). Drawn electrical connections on `page`
/// (`len > 0`, non-fluid, non-core, non-bridge, with at least one numbered wire) are partitioned into maximal
/// connected runs sharing the same first wire in numbering order (joined at shared endpoints). Every wire on the
/// page prints once, on a stretch it runs through. A run's lead prints on one of its runs, one with a stretch the lead
/// runs alone, else the longest, on that run's longest stretch (ties by `stretch_geom`, then ID); its other runs print
/// nothing of it. A wire that leads no run prints on a run that carries it, prints nothing yet and reaches a pin,
/// longest first, on its longest stretch there that carries it; else it is appended after `", "` (in numbering order)
/// to the label of the run whose stretches carrying it are the longest together. Policy Cold.
#[derive(Debug)]
pub struct PageWireNumbers;

type StretchGeom = (i64, i64, i64, i64, (i64, i64), (i64, i64), usize);

struct PageStretch {
    cid: Id<Connection>,
    lead: Id<Connection>,
    wires: Vec<(usize, Id<Connection>)>,
    len: i128,
    geom: StretchGeom,
    ends: [Option<ew_model::EndpointKey>; 2],
}

fn stretch_geom(pts: &[Pt2]) -> (i128, StretchGeom) {
    let len = pts.windows(2).fold(0i128, |acc, w| {
        acc + i128::from(w[1].x.0 - w[0].x.0).abs() + i128::from(w[1].y.0 - w[0].y.0).abs()
    });
    let (min_x, min_y, max_x, max_y) = pts
        .iter()
        .fold((i64::MAX, i64::MAX, i64::MIN, i64::MIN), |(x0, y0, x1, y1), p| {
            (x0.min(p.x.0), y0.min(p.y.0), x1.max(p.x.0), y1.max(p.y.0))
        });
    let a = (pts[0].x.0, pts[0].y.0);
    let b = (pts[pts.len() - 1].x.0, pts[pts.len() - 1].y.0);
    let (e0, e1) = if a <= b { (a, b) } else { (b, a) };
    (len, (min_x, min_y, max_x, max_y, e0, e1, pts.len()))
}

impl Query for PageWireNumbers {
    type Key = Id<Page>;
    type Value = BTreeMap<Id<Connection>, String>;
    const FAMILY: &'static str = "page_wire_numbers";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Id<Page>) -> Arc<BTreeMap<Id<Connection>, String>> {
        let numbers = q.get::<crate::WireNumbers>(());
        let conns = q.connections();
        let mut stretches: Vec<PageStretch> = Vec::new();
        let mut on_page: Vec<(usize, Id<Connection>)> = Vec::new();

        for cid in q.idx().connections_by_page(*key) {
            let Some(c) = conns.get(cid) else {
                continue;
            };
            if matches!(
                c.kind,
                ConnectionKind::Fluid(_) | ConnectionKind::Core(_) | ConnectionKind::Bridge(_)
            ) {
                continue;
            }
            let mut wires: Vec<(usize, Id<Connection>)> = q
                .get::<ConnWireProps>(cid)
                .iter()
                .filter_map(|(w, _)| numbers.number(*w).and(numbers.position(*w)).map(|at| (at, *w)))
                .collect();
            wires.sort_unstable();
            wires.dedup();
            if wires.is_empty() {
                continue;
            }
            let Some(pts) = crate::drawn_path::stretch_points(q, c, *key) else {
                continue;
            };
            let (len, geom) = stretch_geom(&pts);
            if len > 0 {
                on_page.extend(wires.iter().copied());
                stretches.push(PageStretch {
                    cid,
                    lead: wires[0].1,
                    wires,
                    len,
                    geom,
                    ends: [ew_model::EndpointKey::of(&c.a), ew_model::EndpointKey::of(&c.b)],
                });
            }
        }

        // Partition drawn stretches into maximal connected runs sharing the same lead wire.
        let mut by_end: BTreeMap<(Id<Connection>, ew_model::EndpointKey), Vec<usize>> = BTreeMap::new();
        for (i, s) in stretches.iter().enumerate() {
            for end in s.ends.into_iter().flatten() {
                by_end.entry((s.lead, end)).or_default().push(i);
            }
        }
        let mut visited = vec![false; stretches.len()];
        // Each run: its lead, its members, and the stretch that carries its label (its longest).
        let mut runs: Vec<(Id<Connection>, Vec<usize>, usize)> = Vec::new();
        let longest = |members: &[usize], keep: &dyn Fn(&PageStretch) -> bool| {
            members
                .iter()
                .copied()
                .filter(|&i| keep(&stretches[i]))
                .min_by_key(|&i| (Reverse(stretches[i].len), stretches[i].geom, stretches[i].cid))
        };
        for start in 0..stretches.len() {
            if visited[start] {
                continue;
            }
            let lead = stretches[start].lead;
            let mut stack = vec![start];
            let mut comp = Vec::new();
            visited[start] = true;
            while let Some(i) = stack.pop() {
                comp.push(i);
                for end in stretches[i].ends.into_iter().flatten() {
                    if let Some(nbrs) = by_end.get(&(lead, end)) {
                        for &j in nbrs {
                            if !visited[j] {
                                visited[j] = true;
                                stack.push(j);
                            }
                        }
                    }
                }
            }
            if let Some(rep) = longest(&comp, &|_| true) {
                runs.push((lead, comp, rep));
            }
        }

        // Every wire prints once on the page. A lead prints on one of its runs: one with a stretch it runs alone, else
        // its longest; its other runs print nothing of it (two drops a trunk of another wire parts).
        let mut assigned: BTreeMap<Id<Connection>, Vec<Id<Connection>>> = BTreeMap::new();
        let mut labelled: Vec<Option<Id<Connection>>> = vec![None; runs.len()];
        let mut printed: BTreeSet<Id<Connection>> = BTreeSet::new();
        on_page.sort_unstable();
        on_page.dedup();
        for &(_, w) in &on_page {
            let Some(r) = (0..runs.len()).filter(|&r| runs[r].0 == w).min_by_key(|&r| {
                let alone = runs[r].1.iter().any(|&i| stretches[i].wires.len() == 1);
                let rep = &stretches[runs[r].2];
                (!alone, Reverse(rep.len), rep.geom, rep.cid)
            }) else {
                continue;
            };
            let cid = stretches[runs[r].2].cid;
            assigned.insert(cid, vec![w]);
            labelled[r] = Some(cid);
            printed.insert(w);
        }
        // A wire that leads no run prints on a run that carries it: one that prints nothing yet and reaches a pin
        // (a drop of its own), on its longest stretch that carries the wire; else appended after `", "` to the label
        // of the run whose stretches carrying it are the longest together.
        for &(_, w) in &on_page {
            if printed.contains(&w) {
                continue;
            }
            let carries = |i: usize| stretches[i].wires.iter().any(|(_, x)| *x == w);
            let chosen = (0..runs.len())
                .filter_map(|r| {
                    let sum: i128 = runs[r]
                        .1
                        .iter()
                        .filter(|&&i| carries(i))
                        .map(|&i| stretches[i].len)
                        .sum();
                    (sum > 0).then_some((r, sum))
                })
                .min_by_key(|&(r, sum)| {
                    let free_drop = labelled[r].is_none()
                        && runs[r].1.iter().any(|&i| {
                            stretches[i]
                                .ends
                                .iter()
                                .any(|e| matches!(e, Some(ew_model::EndpointKey::Cp(..))))
                        });
                    let rep = &stretches[runs[r].2];
                    (!free_drop, Reverse(sum), Reverse(rep.len), rep.geom, rep.cid)
                });
            let Some((r, _)) = chosen else {
                continue;
            };
            match labelled[r] {
                Some(cid) => assigned.entry(cid).or_default().push(w),
                None => {
                    if let Some(at) = longest(&runs[r].1, &|s| s.wires.iter().any(|(_, x)| *x == w)) {
                        let cid = stretches[at].cid;
                        assigned.insert(cid, vec![w]);
                        labelled[r] = Some(cid);
                    }
                }
            }
            printed.insert(w);
        }

        let mut out = BTreeMap::new();
        for (cid, ws) in assigned {
            let labels: Vec<&str> = ws
                .into_iter()
                .filter_map(|w| numbers.number(w).map(|n| n.label.as_str()))
                .collect();
            if !labels.is_empty() {
                out.insert(cid, labels.join(", "));
            }
        }
        Arc::new(out)
    }
}

/// The numbered physical wire a connection stands for: of the wires it belongs to (several where it is a stretch they
/// share, a star's feed arm or a chain's), the first in the numbering order, so that a copy of its page, whose
/// connections have new IDs, names the same wire; `None` for a connection that forms no numbered wire.
pub fn connection_wire(q: &Q, c: Id<Connection>) -> Option<Id<Connection>> {
    let numbers = q.get::<crate::WireNumbers>(());
    q.get::<ConnWireProps>(c)
        .iter()
        .filter_map(|(w, _)| numbers.number(*w).and(numbers.position(*w)).map(|at| (at, *w)))
        .min()
        .map(|(_, w)| w)
}

/// The live entries of a wire marker: the listed connections that exist and are drawn on the marker's page, in list
/// order (a stale entry of an older file is ignored).
pub fn live_connections(q: &Q, item: &PageItem) -> Vec<Arc<Connection>> {
    let Some(m) = item.kind.wire_marker() else {
        return Vec::new();
    };
    let conns = q.connections();
    m.connections
        .iter()
        .filter_map(|c| conns.get(*c))
        .filter(|c| c.page == Some(item.page))
        .cloned()
        .collect()
}

/// The connections the wire-marker items of a page list (live entries only): they draw no marker of their own.
pub fn grouped_connections(q: &Q, page: Id<Page>) -> BTreeSet<Id<Connection>> {
    let items = q.page_items();
    let mut out = BTreeSet::new();
    for id in q.idx().page_items_by_page(page) {
        if let Some(item) = items.get(id) {
            out.extend(live_connections(q, item).iter().map(|c| c.id));
        }
    }
    out
}

/// A wire-marker item as drawn: its group text and whether it is shown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GroupMarker {
    /// The group text (FR-CON-039; doc 06 §3.6): the distinct effective cross-sections joined by `/`, then one colour
    /// code per connection, ordered by current crossing along the mark's line (left to right on a level line, bottom
    /// to top on an upright line; uncrossed or unrouted wires after in stored list order), separated by spaces.
    pub text: String,
    /// Whether at least one of its connections would show a marker in the project's mode.
    pub shown: bool,
}

/// The group marker of a wire-marker item; `None` for another item.
pub fn group_marker(q: &Q, item: &PageItem) -> Option<GroupMarker> {
    let m = item.kind.wire_marker()?;
    let horizontal = m.angle != Angle2(90_000);
    let mut live: Vec<(usize, Arc<Connection>)> = live_connections(q, item).into_iter().enumerate().collect();
    live.sort_by_key(
        |(idx, c)| match ew_drafting::marks::crossing(&c.route, m.at, horizontal) {
            Some(pos) => (
                0u8,
                if horizontal {
                    i128::from(pos.0)
                } else {
                    -i128::from(pos.0)
                },
                *idx,
            ),
            None => (1u8, 0, *idx),
        },
    );
    let mode = marker_mode(q);
    let shown = live.iter().any(|(_, c)| shows_marker(q, c, mode));
    let mut csas: Vec<String> = Vec::new();
    let mut colours: Vec<String> = Vec::new();
    for (_, c) in &live {
        let e = effective(q, c.id);
        if let Some(t) = e
            .as_ref()
            .and_then(|e| e.csa.as_ref())
            .and_then(|p| csa_text(&p.value))
        {
            if !csas.contains(&t) {
                csas.push(t);
            }
        }
        if let Some(t) = e
            .as_ref()
            .and_then(|e| e.colour.as_ref())
            .map(|p| colour_text(&p.value))
        {
            colours.push(t);
        }
    }
    let mut parts = Vec::new();
    if !csas.is_empty() {
        parts.push(csas.join("/"));
    }
    parts.extend(colours);
    Some(GroupMarker {
        text: crate::printed_measure(q, parts.join(" ")),
        shown,
    })
}

/// A wire marker every live connection of which is a core or a bus line of one cable: the cable's mark, drawn as
/// panel builders draw it (`ew-scene`'s page documentation, "Cable marks").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableMark {
    /// The cable's tag as the marker's page prints it (`-W1`).
    pub tag: String,
    /// The type line under the tag: the cable part's type designation, then the type its cores make ([`cable_type`])
    /// unless the designation already holds it (`TYPE 3G1.5`); that type alone without a designation. Empty for a
    /// further mark of the cable on its page (doc 08 §7.2).
    pub kind: String,
    /// Each live connection with its core's designation (`BN`, `1`, `GNYE`; empty for a bus line), in list order.
    pub cores: CrossedCores,
}

/// The connections a cable mark crosses, each with its core's name.
pub type CrossedCores = Vec<(Id<Connection>, String)>;

/// The type of `cable` in writing ([`cable_type_text`](crate::cable_type_text)): its cores and their cross-section
/// (`3G1.5`, `2X AWG20`), else its part's name; the count alone (`5G`) for a cable without a part.
pub fn cable_type(q: &Q, cable: Id<Device>) -> String {
    let conductors = q.conductors();
    let cores: Vec<_> = (q.idx().conductors_of_cable(cable))
        .filter_map(|c| conductors.get(c))
        .filter(|c| !c.shield)
        .collect();
    let part = crate::part_text::main_part(q, cable);
    crate::part_text::cable_type_text(
        cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
        part.as_ref().and_then(|p| crate::part_text::part_name(&p.item)),
    )
}

/// The cable whose mark a wire-marker item is, with what it crosses ([`CableMark::cores`], each core named): `None` for
/// another item, a marker without live connections, or one that lists a connection which is neither a core nor a bus line
/// of the same cable as the others. A bus line is listed with no core name: the cable carries the whole line.
fn marked_cable(q: &Q, item: &PageItem) -> Option<(Id<Device>, CrossedCores)> {
    item.kind.wire_marker()?;
    let conductors = q.conductors();
    let mut cable: Option<Id<Device>> = None;
    let mut cores = Vec::new();
    for c in live_connections(q, item) {
        let (of, core) = match &c.kind {
            ConnectionKind::Core(k) => {
                let k = conductors.get(*k)?;
                (k.cable, k.core.as_str().to_owned())
            }
            ConnectionKind::Bus(line) => (line.cable?, String::new()),
            _ => return None,
        };
        if *cable.get_or_insert(of) != of {
            return None;
        }
        cores.push((c.id, core));
    }
    Some((cable?, cores))
}

/// The cable mark of a wire-marker item ([`CableMark`]); `None` for an item that is none. Of the marks of one cable on a
/// page the one that crosses the most cores (of equal ones the first by ID) names the type; a further one prints the tag
/// and its cores alone (doc 08 §7.2).
pub fn cable_mark(q: &Q, item: &PageItem) -> Option<CableMark> {
    let (cable, cores) = marked_cable(q, item)?;
    let tag = q.get::<DisplayedTag>((cable, item.page)).as_ref().clone();
    let rank = |item: &PageItem, crossed: usize| (std::cmp::Reverse(crossed), item.id);
    let mine = rank(item, cores.len());
    let further = (q.idx().page_items_by_page(item.page))
        .filter(|id| *id != item.id)
        .filter_map(|id| q.page_items().get(id))
        .any(|other| {
            marked_cable(q, other).is_some_and(|(c, crossed)| c == cable && rank(other, crossed.len()) < mine)
        });
    if further {
        return Some(CableMark {
            tag,
            kind: String::new(),
            cores,
        });
    }
    let of_cores = cable_type(q, cable);
    let squeeze = |s: &str| s.to_lowercase().replace([' ', '×'], "").replace(',', ".");
    let designation = crate::part_text::main_part(q, cable)
        .and_then(|p| Some(p.item.type_designation.as_ref()?.as_str().to_owned()));
    let kind = match designation {
        Some(t) if squeeze(&t).contains(&squeeze(&of_cores)) => t,
        Some(t) => format!("{t} {of_cores}"),
        None => of_cores,
    };
    Some(CableMark { tag, kind, cores })
}

#[cfg(test)]
mod tests {
    use ew_units::Nm;

    use super::*;

    fn p(x: i64, y: i64) -> Pt2 {
        Pt2::new(Nm(x), Nm(y))
    }

    #[test]
    fn containment_is_even_odd_with_the_boundary_inside() {
        let square = [p(0, 0), p(10, 0), p(10, 10), p(0, 10)];
        assert!(outline_contains(&square, p(5, 5)));
        assert!(outline_contains(&square, p(0, 5)), "an edge is inside");
        assert!(outline_contains(&square, p(10, 10)), "a vertex is inside");
        assert!(!outline_contains(&square, p(11, 5)));
        assert!(!outline_contains(&square, p(5, -1)));
        // A concave outline: the notch is outside.
        let u = [
            p(0, 0),
            p(30, 0),
            p(30, 30),
            p(20, 30),
            p(20, 10),
            p(10, 10),
            p(10, 30),
            p(0, 30),
        ];
        assert!(!outline_contains(&u, p(15, 20)));
        assert!(outline_contains(&u, p(5, 20)));
        assert!(outline_contains(&u, p(15, 5)));
        // A ray through a vertex counts once.
        let diamond = [p(10, 0), p(20, 10), p(10, 20), p(0, 10)];
        assert!(outline_contains(&diamond, p(10, 10)));
        assert!(!outline_contains(&diamond, p(-5, 10)));
        // Coordinates at the format's bound (±(2⁵³ − 1) nm) do not overflow.
        let m = (1i64 << 53) - 1;
        let big = [p(-m, -m), p(m, -m), p(m, m)];
        assert!(outline_contains(&big, p(0, 0)));
        assert!(!outline_contains(&big, p(-m, m)));
    }

    #[test]
    fn area_is_absolute_and_exact() {
        let cw = [p(0, 0), p(0, 10), p(10, 10), p(10, 0)];
        let ccw = [p(0, 0), p(10, 0), p(10, 10), p(0, 10)];
        assert_eq!(outline_area2(&cw), 200);
        assert_eq!(outline_area2(&ccw), 200);
    }

    #[test]
    fn marker_modes_round_trip_their_names() {
        for m in MarkerMode::ALL {
            assert_eq!(MarkerMode::from_name(m.name()), Some(m));
        }
        assert_eq!(MarkerMode::from_name("some"), None);
    }
}
