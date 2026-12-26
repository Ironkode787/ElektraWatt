// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A page as the layout sees it and its measure in words: [`Session::page_draft`] is the page in ticks
//! (`ew_drafting::DraftPage`, docs/design/06a-drafting.md §2), the labels layer's (`ew-scene`'s `draft` builds it from
//! the page's view, with the scene's text sizes) with each wire's supply rank from its potential and the page's kind;
//! the router reads it (`crate::routing`). [`Session::layout_report`] measures one page or every schematic page with
//! `ew_drafting::measure` and names what it finds the way the page prints it, for `ew layout`; the layout rules
//! (EW-CORE-067 to -070, -072 to -077) read the same measure.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use ew_derive::{CellOf, CpRef, DisplayedTag, PageOrder, PageRef, PotentialFlow, PotentialPartition, Q};
use ew_dl::Layer;
use ew_drafting::consts::TICKS_PER_STEP;
use ew_drafting::{DraftPage, Passed, Quality, TextRef};
use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_schema::{PageType, Representation};
use ew_units::{Grid, Nm, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::editing::{PageTables, TableCp, TableEnd};
use super::layers::page_layer;
use crate::Session;
use crate::commands::MoveReps;

/// Why a layout report is refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LayoutError {
    /// No page of the page order has this folio.
    NoFolio(String),
    /// The folio names a page that is not drawn (a section divider or a generated report page).
    NotDrawn(String),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::NoFolio(folio) => write!(f, "the page order has no folio `{folio}`"),
            LayoutError::NotDrawn(folio) => write!(
                f,
                "folio `{folio}` is not a drawn page: a section divider or a generated page has no wires"
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

/// A point in page nm, `[x, y]`.
pub type LayoutPoint = [i64; 2];

/// The layout of one page in words: the measure's figures (docs/design/06a-drafting.md §1.2 and §9.2) and each item
/// behind them.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageLayout {
    /// The printed folio label.
    pub folio: String,
    /// The faults F2 to F7, together.
    pub faults: usize,
    /// The wires without a route between two different points.
    pub unrouted: usize,
    /// The cost C1 to C8, in grid steps of wire, rounded.
    pub cost: i64,
    /// The wires drawn straight.
    pub straight: usize,
    /// Every wire, routed or not.
    pub wires: usize,
    /// The routes' length against the city-block distance of their ends, in percent.
    pub detour: i64,
    /// The texts the program placed off their first place.
    pub labels_moved: usize,
    /// The connections running through a connection point or a junction they do not end at.
    pub touches: Vec<LayoutTouch>,
    /// The pairs of connections running along each other.
    pub overlaps: Vec<LayoutPair>,
    /// The connections through a symbol's body (or a black box), but straight out of their own pins.
    pub through_symbols: Vec<LayoutThrough>,
    /// The junctions with four or more arms.
    pub four_way_junctions: Vec<LayoutJunction>,
    /// The pairs of connections whose corners meet without a junction.
    pub false_joints: Vec<LayoutCrossing>,
    /// The symbols on another symbol or outside the drawing area.
    pub parts_on_parts: Vec<LayoutParts>,
    /// The connections through a text.
    pub through_texts: Vec<LayoutThrough>,
    /// The texts on another text.
    pub texts_on_texts: Vec<LayoutTexts>,
    /// The texts on a symbol they do not belong to.
    pub texts_on_symbols: Vec<LayoutTexts>,
    /// The texts outside the drawing area.
    pub texts_outside: Vec<String>,
    /// The texts of a card too long for their cells, `other` the card: they print too small to be read or run out.
    pub texts_too_long: Vec<LayoutTexts>,
    /// The points where two connections cross.
    pub crossings: Vec<LayoutCrossing>,
    /// The connections with bends.
    pub bends: Vec<LayoutBends>,
    /// The connections with turn-backs (three runs in a row of which the third runs against the first).
    pub turn_backs: Vec<LayoutBends>,
}

impl PageLayout {
    /// The faults F2 to F7.
    pub fn hard(&self) -> usize {
        self.faults
    }

    /// The bends of every connection together.
    pub fn bend_total(&self) -> usize {
        self.bends.iter().map(|b| b.bends).sum()
    }
}

/// A connection running through a point it does not end at.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutTouch {
    /// The connection, by its ends (`-E55:PE → -X1:PE`).
    pub connection: String,
    /// The connection point's label, or `the junction` (its cell names it).
    pub point: String,
    /// Where, in page nm.
    pub at: LayoutPoint,
    /// The frame cell there (`C4`); empty off the drawing area or without a frame grid.
    pub cell: String,
}

/// Two connections running along each other.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutPair {
    /// The first connection, by its ends.
    pub connection: String,
    /// The other connection, by its ends.
    pub other: String,
    /// The stretches they share, each from its smaller end to its larger, in page nm.
    pub stretches: Vec<[LayoutPoint; 2]>,
    /// The frame cell at the first stretch's start.
    pub cell: String,
}

/// F4 or C4: a connection through a symbol's body or a text.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutThrough {
    /// The connection, by its ends.
    pub connection: String,
    /// The symbol (its device's tag as the page prints it, `interruption point <name>`, else its symbol's key), or the
    /// text's owner so named.
    pub symbol: String,
    /// The stretches inside, in the connection's direction, in page nm.
    pub stretches: Vec<[LayoutPoint; 2]>,
    /// The frame cell at the first stretch's start.
    pub cell: String,
}

/// C3 or F6: two connections meeting at a point.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutCrossing {
    /// The first connection, by its ends.
    pub connection: String,
    /// The other connection, by its ends.
    pub other: String,
    /// Where, in page nm.
    pub at: LayoutPoint,
    /// The frame cell there.
    pub cell: String,
}

/// C2 or a turn-back: a connection and how many.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutBends {
    /// The connection, by its ends.
    pub connection: String,
    /// How many, at least one.
    pub bends: usize,
}

/// A junction with four or more arms.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutJunction {
    /// The junction's arms, at least four.
    pub arms: usize,
    /// Where, in page nm.
    pub at: LayoutPoint,
    /// The frame cell there.
    pub cell: String,
}

/// A symbol on another symbol, or outside the drawing area.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutParts {
    /// The symbol, named as [`LayoutThrough::symbol`].
    pub symbol: String,
    /// The symbol it lies on; empty where it leaves the drawing area.
    pub other: String,
}

/// A text on another text or on a symbol.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutTexts {
    /// The text as it prints.
    pub text: String,
    /// The other text as it prints, or the symbol named as [`LayoutThrough::symbol`].
    pub other: String,
    /// The frame cell at the text.
    pub cell: String,
}

/// The page-order entry of `folio`.
fn entry_of(q: &Q, folio: &str) -> Result<PageRef, LayoutError> {
    q.get::<PageOrder>(())
        .by_folio(folio)
        .map(|e| e.page)
        .ok_or_else(|| LayoutError::NoFolio(folio.to_owned()))
}

/// The frame cell of the point `p` on `page` as printed (`C4`); empty off the drawing area or without a frame grid.
fn cell_text(q: &Q, page: Id<ew_schema::Page>, p: (i64, i64)) -> String {
    q.get::<CellOf>((page, Pt2::new(Nm(p.0), Nm(p.1))))
        .as_ref()
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// A connection of `tables` named by its ends (`-E55:PE → -X1:PE`, `the junction in C11 → E56:X2`) as the layout
/// rules' findings name it, each end in the reader's language by the rule messages' words; empty for one
/// the page does not draw.
fn connection_text(q: &Q, tables: &PageTables, id: Uuid) -> crate::checks::rules::Named {
    use crate::TextArg;
    let page: Id<ew_schema::Page> = Id::from_uuid(tables.page);
    let end = |e: &TableEnd| -> TextArg {
        match e {
            TableEnd::Cp { function, idx } => tables
                .cps
                .iter()
                .find(|cp| cp.function == *function && cp.idx == *idx)
                .map_or_else(
                    || ew_checks::text!("word-a-connection-point-of-another-page").into(),
                    |cp| cp_text(q, cp).into(),
                ),
            TableEnd::Junction { id } => match tables.junctions.iter().find(|j| j.id == *id) {
                Some(j) => match cell_text(q, page, j.at) {
                    c if c.is_empty() => ew_derive::text::record(ew_schema::Kind::Junction).into(),
                    c => ew_derive::text::junction_in(c).into(),
                },
                None => ew_derive::text::record(ew_schema::Kind::Junction).into(),
            },
        }
    };
    tables.connections.iter().find(|c| c.id == id).map_or_else(
        || String::new().into(),
        |c| rules::connection_words(end(&c.a), end(&c.b)).into(),
    )
}

/// [`connection_text`] by key, in the reader's language; `None` for a connection the page does not draw.
fn connection_words_text(q: &Q, tables: &PageTables, id: Uuid) -> Option<crate::Text> {
    let page: Id<ew_schema::Page> = Id::from_uuid(tables.page);
    let end = |e: &TableEnd| -> crate::TextArg {
        match e {
            TableEnd::Cp { function, idx } => tables
                .cps
                .iter()
                .find(|cp| cp.function == *function && cp.idx == *idx)
                .map_or_else(
                    || text!("refusal-words-cp-other-page").into(),
                    |cp| cp_text(q, cp).into(),
                ),
            TableEnd::Junction { id } => match tables.junctions.iter().find(|j| j.id == *id) {
                Some(j) => match cell_text(q, page, j.at) {
                    c if c.is_empty() => ew_derive::text::record(ew_schema::Kind::Junction).into(),
                    c => ew_derive::text::junction_in(c).into(),
                },
                None => ew_derive::text::record(ew_schema::Kind::Junction).into(),
            },
        }
    };
    tables
        .connections
        .iter()
        .find(|c| c.id == id)
        .map(|c| ew_commands::text!("refusal-words-connection", end(&c.a), end(&c.b)))
}

/// The owner `id` of a body or a text box of `tables` in words: a representation's device tag as the page prints it,
/// `interruption point <name>`, else its symbol's key; a free text, a cable mark or a structure box by its text.
fn symbol_text(q: &Q, tables: &PageTables, id: Uuid) -> String {
    let page: Id<ew_schema::Page> = Id::from_uuid(tables.page);
    let Some(r) = tables.reps.iter().find(|r| r.id == id) else {
        // A free text, a cable mark or a structure box's caption.
        if let Some(t) = tables.items.iter().find(|i| i.id == id) {
            let what = if t.kind == "free_text" {
                "free text"
            } else {
                "cable mark"
            };
            return format!("the {what} \"{}\"", t.text.clone().unwrap_or_default());
        }
        return tables
            .structure_boxes
            .iter()
            .find(|b| b.id == id)
            .map(|b| format!("the structure box \"{}\"", b.caption))
            .unwrap_or_default();
    };
    if let Some(ip) = &r.ip {
        return format!("interruption point {}", ip.name);
    }
    match r.device {
        Some(d) => signed(
            q,
            Some(Id::from_uuid(d)),
            q.get::<DisplayedTag>((Id::from_uuid(d), page)).as_ref(),
        ),
        None => r.symbol_key.clone(),
    }
}

/// A connection point of the page in the layout words: its label with its device's tag signed ([`signed`]).
fn cp_text(q: &Q, cp: &TableCp) -> String {
    let device = q
        .functions()
        .get(Id::from_uuid(cp.function))
        .and_then(|f| f.device);
    signed(q, device, &cp.label)
}

/// `text`, which names a CP or a representation of `device` as the page prints its tag, with the tag's product sign
/// also where a frozen tag hides it on pages (`G1:+` → `-G1:+`): the layout rules and the route card name a device by
/// its tag with its prefix, as the `{wire}` and the other rules do (the window check's F4).
fn signed(q: &Q, device: Option<Id<ew_schema::Device>>, text: &str) -> String {
    let tag = device.and_then(|d| q.get::<ew_derive::DeviceTag>(d).as_ref().clone());
    let Some(tag) = tag.filter(|t| !t.sign_on_pages) else {
        return text.to_owned();
    };
    let shown = tag.short();
    let full = ew_derive::Tag {
        sign_on_pages: true,
        ..tag
    }
    .short();
    match text.strip_prefix(shown.as_str()) {
        Some(rest) if !shown.is_empty() => format!("{full}{rest}"),
        _ => text.to_owned(),
    }
}

/// The text runs the labels layer draws on `page` for the owners in `owners`: each run's owner, its box in page nm and
/// its text.
fn text_runs(q: &Q, page: PageRef, owners: &BTreeSet<Uuid>) -> Vec<(Uuid, [i64; 4], String)> {
    type Runs = Vec<(Uuid, [i64; 4], String)>;
    fn walk(
        items: &[ew_dl::Item],
        map: &dyn Fn(Pt2) -> Pt2,
        owner: Option<Uuid>,
        owners: &BTreeSet<Uuid>,
        out: &mut Runs,
    ) {
        for item in items {
            let owner = item.entity.map(|e| e.0).or(owner);
            match &item.kind {
                ew_dl::ItemKind::Glyphs(run) => {
                    if let Some(o) = owner.filter(|o| owners.contains(o)) {
                        let p = run.layout_quad().map(map);
                        let (xs, ys) = (p.iter().map(|p| p.x.0), p.iter().map(|p| p.y.0));
                        let rect = [
                            xs.clone().min().unwrap_or(0),
                            ys.clone().min().unwrap_or(0),
                            xs.max().unwrap_or(0),
                            ys.max().unwrap_or(0),
                        ];
                        out.push((o, rect, run.text.clone()));
                    }
                }
                ew_dl::ItemKind::Group(g) => {
                    let t = g.transform.unwrap_or(ew_dl::Transform::IDENTITY);
                    walk(&g.items, &|p| map(t.apply(p)), owner, owners, out);
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(
        &page_layer(q, page, Layer::Labels).list.items,
        &|p| p,
        None,
        owners,
        &mut out,
    );
    out
}

/// What the layout reads of the records of page `page` beside their geometry (`ew_scene::page::DraftFacts`): the page's
/// kind, the supply type of each wire's potential (by the potential of an end CP), and what its records say each
/// representation is ([`part_facts`]). The labels layer reads it; the scene builds the layout's page whole from it.
pub(crate) fn draft_facts(q: &Q, page: PageRef, drawn: Id<ew_schema::Page>) -> ew_scene::page::DraftFacts {
    let kind = match q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.page == page)
        .map(|e| &e.kind)
    {
        Some(PageType::Fluid) => ew_drafting::PageKind::Fluid,
        Some(PageType::BusTopology) => ew_drafting::PageKind::Bus,
        _ => ew_drafting::PageKind::Electrical,
    };
    let partition = q.get::<PotentialPartition>(());
    let supply = q
        .idx()
        .connections_by_page(drawn)
        .filter_map(|c| {
            let con = q.connections().get(c)?;
            let ptype = [&con.a, &con.b].into_iter().find_map(|e| {
                let ew_schema::Endpoint::Cp(function, idx) = e else {
                    return None;
                };
                let p = partition.potential_at(CpRef::new(*function, *idx).key())?;
                let flow = q.get::<PotentialFlow>(p.id);
                let ptype = flow.as_ref().as_ref()?.ptype.as_ref()?.value.clone();
                (!matches!(
                    ptype,
                    ew_schema::PotentialType::Signal
                        | ew_schema::PotentialType::Undefined
                        | ew_schema::PotentialType::Unknown(_)
                ))
                .then_some(ptype)
            })?;
            Some((c.as_uuid(), ptype))
        })
        .collect();
    let parts = q
        .idx()
        .reps_by_page(drawn)
        .filter_map(|r| Some((r.as_uuid(), part_facts(q, kind, q.reps().get(r)?))))
        .collect();
    ew_scene::page::DraftFacts { kind, supply, parts }
}

/// What a representation's records say it is for the rules of the placer (docs/design/06a-drafting.md §1.6, §2.2), on
/// a page of `kind`: the direction of the interruption point it draws; on a fluid page its role by its function
/// definitions (air preparation the source, working ports a valve, consumer ports an actuator); on a bus page by its
/// part's bus ports (one that leads a controller, else a station); a drawn box of a PLC module with channels a card; a
/// cylinder sensor's mark ([`is_sensor_mark`]) on any page.
fn part_facts(
    q: &Q,
    kind: ew_drafting::PageKind,
    rep: &ew_schema::Representation,
) -> ew_scene::page::PartFacts {
    let functions: Vec<Id<ew_schema::Function>> = rep.functions.clone();
    let ip = (functions.first())
        .and_then(|f| q.functions().get(*f))
        .and_then(|f| match &f.kind {
            ew_schema::FunctionKind::Ip(ip) => Some(ip.direction.clone()),
            _ => None,
        });
    let device = functions
        .first()
        .and_then(|f| q.functions().get(*f))
        .and_then(|f| f.device);
    let role = match ip {
        Some(_) => None,
        None if is_sensor_mark(q, rep) => Some(ew_drafting::Role::SensorMark),
        None => role(q, kind, rep, &functions, device),
    };
    ew_scene::page::PartFacts { role, ip }
}

/// Whether `rep` draws a cylinder sensor's mark: its first function's definition is a mark (doc 11 §3.4 rule 2).
fn is_sensor_mark(q: &Q, rep: &ew_schema::Representation) -> bool {
    (rep.functions.first())
        .and_then(|f| q.functions().get(*f))
        .and_then(|f| q.fndefs().get(f.def))
        .is_some_and(|d| d.item.is_mark())
}

/// The role of a representation of `functions` and `device` by its records (see [`part_facts`]); `None` for none.
fn role(
    q: &Q,
    kind: ew_drafting::PageKind,
    rep: &ew_schema::Representation,
    functions: &[Id<ew_schema::Function>],
    device: Option<Id<ew_schema::Device>>,
) -> Option<ew_drafting::Role> {
    use ew_drafting::{PageKind, Role};
    use ew_schema::{FluidPortRole, PortRole};
    match kind {
        PageKind::Fluid => {
            let defs: Vec<_> = functions
                .iter()
                .filter_map(|f| q.functions().get(*f))
                .filter_map(|f| q.fndefs().get(f.def))
                .collect();
            if defs
                .iter()
                .any(|d| d.item.category.0.as_str() == "AirPreparation")
            {
                return Some(Role::Source);
            }
            let ports: Vec<FluidPortRole> = defs
                .iter()
                .flat_map(|d| d.item.cps.iter().filter_map(|c| c.port_role.clone()))
                .collect();
            if ports
                .iter()
                .any(|r| matches!(r, FluidPortRole::Working2 | FluidPortRole::Working4))
            {
                return Some(Role::Valve);
            }
            if ports.contains(&FluidPortRole::Consumer) {
                return Some(Role::Actuator);
            }
        }
        PageKind::Bus => {
            let roles: Vec<PortRole> = device
                .and_then(|d| q.devices().get(d))
                .map(|d| {
                    d.parts
                        .iter()
                        .filter_map(|u| q.parts().get(u.part.copy))
                        .filter_map(|c| c.item.sections.bus.clone())
                        .flat_map(|b| b.ports.into_iter().map(|p| p.role))
                        .collect()
                })
                .unwrap_or_default();
            if roles
                .iter()
                .any(|r| matches!(r, PortRole::Master | PortRole::Controller))
            {
                return Some(Role::Controller);
            }
            if !roles.is_empty() {
                return Some(Role::Station);
            }
        }
        PageKind::Electrical => {}
    }
    let card = rep.box_.is_some()
        && device
            .and_then(|d| ew_derive::module_part(q, d))
            .is_some_and(|(_, plc)| plc.channel_count() > 0);
    card.then_some(Role::Card)
}

/// The page as the layout sees it: the labels layer's page, which the scene builds whole (texts at their sizes, its
/// one conversion into ticks, the page's kind, each wire's supply rank, each part's role, the parts a structure box
/// fences).
fn draft(q: &Q, page: PageRef) -> DraftPage {
    page_layer(q, page, Layer::Labels)
        .draft
        .as_deref()
        .cloned()
        .unwrap_or_default()
}

/// The drawn page `page` as the layout sees it; `None` for one that is no schematic page.
pub(super) fn drawn_draft(q: &Q, page: Id<ew_schema::Page>) -> Option<Arc<DraftPage>> {
    page_layer(q, PageRef::Drawn(page), Layer::Labels).draft.clone()
}

/// The symbol `rep` of the drawn page `page` in a sentence, named as the layout rules name it.
pub(super) fn symbol_words(
    q: &Q,
    page: Id<ew_schema::Page>,
    rep: Id<ew_schema::Representation>,
) -> Option<crate::TextArg> {
    let tables = PageTables::of(q, &super::folio_of(q, page)?)?;
    let mut words = String::new();
    let reader = reader(q, PageRef::Drawn(page), &tables);
    Some(name_words(reader.symbol_name(rep.as_uuid(), &mut words)))
}

/// A symbol's or a pin's name in a sentence, in the reader's language.
fn name_words(name: rules::SymbolName<'_>) -> crate::TextArg {
    match name {
        rules::SymbolName::Device(tag) => tag.into(),
        rules::SymbolName::Ip(name) => text!("texts-of-ip", name).into(),
        rules::SymbolName::SensorMark(tag) => text!("texts-of-sensor-mark", tag).into(),
    }
}

/// A sentence for each two of `pins`, which stand on one point of the drawn page `page` without a wire that shows,
/// named as EW-CORE-077 names them, down the page and from left to right.
pub(super) fn pins_words(
    q: &Q,
    page: Id<ew_schema::Page>,
    pins: &[[ew_drafting::PinId; 2]],
) -> Vec<crate::Text> {
    let Some(tables) = super::folio_of(q, page).and_then(|folio| PageTables::of(q, &folio)) else {
        return Vec::new();
    };
    let reader = reader(q, PageRef::Drawn(page), &tables);
    let cp = |pin: ew_drafting::PinId| tables.cps.iter().find(|cp| cp.id == pin.0);
    let mut met: Vec<_> = (pins.iter())
        .filter_map(|[a, b]| Some((cp(*a)?, cp(*b)?)))
        .collect();
    met.sort_by_key(|(a, _)| (a.at.1, a.at.0));
    (met.into_iter())
        .map(|(a, b)| {
            let [this, other] = [a, b].map(|cp| name_words(reader.pin_name(cp.rep, cp, &mut String::new())));
            if a.fluid && b.fluid {
                text!("pins-on-one-point-tube", this, other)
            } else {
                text!("pins-on-one-point", this, other)
            }
        })
        .collect()
}

/// The text of `owner` in `runs` whose box fits `r` best (their shared area over the area both cover), the first of
/// several alike: a cable mark's tag may hold a core's name whole, and a stretch of wire crosses one line of a text.
fn text_in(runs: &[(Uuid, [i64; 4], String)], owner: Uuid, r: [i64; 4]) -> Option<&str> {
    let area = |b: [i64; 4]| i128::from((b[2] - b[0]).max(0)) * i128::from((b[3] - b[1]).max(0));
    let cover = |b: [i64; 4]| {
        let both = area([b[0].max(r[0]), b[1].max(r[1]), b[2].min(r[2]), b[3].min(r[3])]);
        both * 1_000_000 / (area(b) + area(r) - both).max(1)
    };
    // The greatest from the end is the first of several alike.
    runs.iter()
        .rev()
        .filter(|(o, _, _)| *o == owner)
        .max_by_key(|(_, b, _)| cover(*b))
        .map(|(_, _, text)| text.as_str())
}

/// Where symbols moved onto another page stand there ([`Session::landing`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Landing {
    /// The displacement from where they stood on the page they leave.
    pub delta: Pt2,
    /// Whether they stand clear there; `false` where the page has no room for them.
    pub clear: bool,
}

/// Devices whose location a change of the project changes ([`Session::relocated`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Relocated {
    /// Their tags, as they were.
    pub devices: Vec<String>,
    /// The location they leave (`+CAB`); empty for none.
    pub from: String,
    /// The location they take; empty for none.
    pub to: String,
}

/// Which place on a page keeps its devices where they are installed ([`Session::landing`]).
struct Fences<'a> {
    q: &'a Q,
    /// The structure boxes of the page, the innermost first.
    boxes: Vec<std::sync::Arc<ew_schema::StructureBox>>,
    /// The moved symbols of devices: the anchor on the page, the device's structure, and whether it keeps its location
    /// outside every box.
    devices: Vec<(Pt2, std::sync::Arc<ew_derive::ResolvedStructure>, bool)>,
}

impl Fences<'_> {
    /// The fences of `page` for the symbols `reps`, whose devices are read from `q` and which stand in `after` where
    /// they stood on the page they leave.
    fn of<'a>(q: &'a Q, after: &Q, page: Id<ew_schema::Page>, reps: &[Id<Representation>]) -> Fences<'a> {
        use ew_derive::SlotSource;
        let mut boxes: Vec<_> = (q.idx().structure_boxes_by_page(page))
            .filter_map(|b| q.structure_boxes().get(b).cloned())
            .collect();
        boxes.sort_by_key(|b| (ew_derive::outline_area2(&b.outline), b.id));
        let there = q.get::<ew_derive::PageStructure>(page).node(Aspect::Location);
        let devices = (reps.iter())
            .filter_map(|r| {
                let rep = q.reps().get(*r)?;
                let device = (rep.functions.iter()).find_map(|f| q.functions().get(*f)?.device)?;
                let own = q.get::<ew_derive::StructureOf>(device);
                let location = own.slots.get(&Aspect::Location);
                let follows = *q.get::<ew_derive::MainRep>(device) == Some(*r)
                    && !location
                        .is_some_and(|s| matches!(s.source, SlotSource::Explicit | SlotSource::Parent));
                let keeps = !follows || location.map(|s| s.node) == there;
                Some((ew_derive::anchor_point(after, *r)?, own, keeps))
            })
            .collect();
        Fences { q, boxes, devices }
    }

    /// Whether every device keeps its location with the symbols moved by `by`; with `on_page`, one that takes it from
    /// its page may take that of this page.
    fn keep(&self, by: Pt2, on_page: bool) -> bool {
        self.devices.iter().all(|(at, own, keeps)| {
            let at = Pt2::new(Nm(at.x.0 + by.x.0), Nm(at.y.0 + by.y.0));
            let keeps = *keeps || on_page;
            (self.boxes.iter())
                .find(|b| ew_derive::outline_contains(&b.outline, at))
                .map_or(keeps, |b| ew_derive::box_keeps(self.q, b, own, keeps))
        })
    }

    /// The outlines of the boxes, which nothing may stand across.
    fn outlines(&self, ticks: crate::routing::Ticks) -> Vec<ew_drafting::Rect> {
        (self.boxes.iter())
            .flat_map(|b| {
                let next = b.outline.iter().cycle().skip(1);
                b.outline.iter().zip(next)
            })
            .map(|(a, b)| ew_drafting::Rect::new(ticks.point(*a).0, ticks.point(*b).0))
            .collect()
    }
}

/// What `after`, a page once symbols came onto it, holds more than `on`, the page before: the symbols, the wires and
/// junctions that came with them, and the texts of these.
fn arrived(on: &DraftPage, mut after: DraftPage) -> DraftPage {
    let there: BTreeSet<Uuid> = (on.parts.iter().map(|p| p.id.0))
        .chain(on.wires.iter().map(|w| w.id.0))
        .chain(on.junctions.iter().map(|j| j.id.0))
        .chain(on.marks.iter().map(|m| m.id.0))
        .chain(on.fixed_texts.iter().map(|t| t.owner))
        .collect();
    let came = |id: Uuid| !there.contains(&id);
    after.parts.retain(|p| came(p.id.0));
    after.wires.retain(|w| came(w.id.0));
    after.junctions.retain(|j| came(j.id.0));
    after.marks.retain(|m| came(m.id.0));
    after.fixed_texts.retain(|t| came(t.owner));
    after.labels.retain(|l| match l.owner {
        ew_drafting::Owner::Part(p) => came(p.0),
        ew_drafting::Owner::Wire(w) => came(w.0),
        ew_drafting::Owner::Mark(m) => came(m.0),
    });
    after
}

/// What a page's findings are named by: the page's records, its grid and the labels layer's texts.
struct Reader<'a> {
    q: &'a Q,
    page_ref: PageRef,
    tables: &'a PageTables,
    grid: Grid,
    /// The labels layer's runs of the texts' owners, read once a text is named.
    runs: std::cell::OnceCell<Vec<(Uuid, [i64; 4], String)>>,
}

impl Reader<'_> {
    fn page(&self) -> Id<ew_schema::Page> {
        Id::from_uuid(self.tables.page)
    }

    /// A tick in page nm.
    fn nm(&self, t: i32) -> i64 {
        crate::routing::Ticks::of(self.grid).nm(t)
    }

    fn point(&self, p: ew_drafting::Pt) -> (i64, i64) {
        (self.nm(p.x), self.nm(p.y))
    }

    fn rect(&self, r: ew_drafting::Rect) -> [i64; 4] {
        [self.nm(r.x0), self.nm(r.y0), self.nm(r.x1), self.nm(r.y1)]
    }

    fn cell(&self, p: ew_drafting::Pt) -> String {
        cell_text(self.q, self.page(), self.point(p))
    }

    fn stretches(&self, s: &[ew_drafting::geom::Seg]) -> Vec<[LayoutPoint; 2]> {
        s.iter()
            .map(|(a, b)| {
                let (a, b) = (self.point(*a), self.point(*b));
                [[a.0, a.1], [b.0, b.1]]
            })
            .collect()
    }

    fn connection(&self, w: ew_drafting::WireId) -> String {
        connection_text(self.q, self.tables, w.0).to_string()
    }

    fn symbol(&self, id: Uuid) -> String {
        symbol_text(self.q, self.tables, id)
    }

    /// The owner of a text in words: a symbol as [`Reader::symbol`] names it, a wire by its ends (its number).
    fn text_owner_words(&self, id: Uuid) -> String {
        if self.tables.connections.iter().any(|c| c.id == id) {
            format!("wire {}", connection_text(self.q, self.tables, id))
        } else {
            self.symbol(id)
        }
    }

    /// An interruption point's name, which each language words itself.
    fn ip_name(&self, rep: Uuid) -> Option<&str> {
        self.tables
            .reps
            .iter()
            .find(|r| r.id == rep)
            .and_then(|r| r.ip.as_ref())
            .map(|ip| ip.name.as_str())
    }

    /// The owner of a text and its box on the page.
    fn text_owner(&self, t: TextRef, labels: &[ew_drafting::Settled]) -> (Uuid, ew_drafting::Rect) {
        match t {
            TextRef::Label(id) => (
                id.owner,
                labels
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(ew_drafting::Rect::default, |s| s.rect),
            ),
            TextRef::Fixed(owner, rect) => (owner, rect),
        }
    }

    /// The text `owner` prints at `rect` ([`text_in`]).
    fn text(&self, owner: Uuid, rect: ew_drafting::Rect) -> String {
        let runs = self.runs.get_or_init(|| {
            let owners: BTreeSet<Uuid> = self
                .tables
                .reps
                .iter()
                .map(|r| r.id)
                .chain(self.tables.items.iter().map(|i| i.id))
                .chain(self.tables.structure_boxes.iter().map(|b| b.id))
                .chain(self.tables.connections.iter().map(|c| c.id))
                .collect();
            text_runs(self.q, self.page_ref, &owners)
        });
        text_in(runs, owner, self.rect(rect.grown(1)))
            .unwrap_or_default()
            .to_owned()
    }

    /// The text `owner` prints in `rect`, its box, where `other` lies on it: a free text of several lines is one box,
    /// and the line meant is the one that is hit.
    fn text_met(&self, owner: Uuid, rect: ew_drafting::Rect, other: ew_drafting::Rect) -> String {
        let lines = (self.tables.items.iter()).any(|i| i.id == owner && i.kind == "free_text");
        let met = ew_drafting::Rect {
            x0: rect.x0.max(other.x0),
            y0: rect.y0.max(other.y0),
            x1: rect.x1.min(other.x1),
            y1: rect.y1.min(other.y1),
        };
        self.text(owner, if lines { met } else { rect })
    }

    /// A representation as a layout rule names it: an interruption point by its name, else by `words`, its tag; a
    /// cylinder sensor's mark as its sensor's.
    fn symbol_name<'b>(&'b self, rep: Uuid, words: &'b mut String) -> rules::SymbolName<'b> {
        if let Some(n) = self.ip_name(rep) {
            return rules::SymbolName::Ip(n);
        }
        *words = self.symbol(rep);
        let words: &'b String = words;
        let mark = (self.q.reps().get(Id::from_uuid(rep))).is_some_and(|r| is_sensor_mark(self.q, r));
        if mark {
            rules::SymbolName::SensorMark(words)
        } else {
            rules::SymbolName::Device(words)
        }
    }

    /// The pin `cp` of a representation as a layout rule names it: an interruption point by its name, else by `words`,
    /// the pin's label.
    fn pin_name<'b>(&'b self, rep: Uuid, cp: &TableCp, words: &'b mut String) -> rules::SymbolName<'b> {
        if let Some(n) = self.ip_name(rep) {
            return rules::SymbolName::Ip(n);
        }
        *words = cp_text(self.q, cp);
        rules::SymbolName::Device(words)
    }

    /// The owner of a text as a layout rule names it.
    fn owner<'b>(&'b self, owner: Uuid, words: &'b mut crate::checks::rules::Named) -> rules::TextOwner<'b> {
        if let Some(name) = self.ip_name(owner) {
            return rules::TextOwner::Ip {
                rep: Id::from_uuid(owner),
                name,
            };
        }
        if self.tables.reps.iter().any(|r| r.id == owner) {
            *words = self.symbol(owner).into();
            let device: &'b crate::checks::rules::Named = words;
            return rules::TextOwner::Symbol {
                rep: Id::from_uuid(owner),
                device,
            };
        }
        if self.tables.connections.iter().any(|c| c.id == owner) {
            *words = connection_text(self.q, self.tables, owner);
            let words: &'b crate::checks::rules::Named = words;
            return rules::TextOwner::Wire {
                id: Id::from_uuid(owner),
                words,
            };
        }
        match self.tables.items.iter().find(|i| i.id == owner) {
            Some(i) if i.kind == "free_text" => rules::TextOwner::FreeText(Id::from_uuid(owner)),
            Some(_) => rules::TextOwner::Mark(Id::from_uuid(owner)),
            None => rules::TextOwner::StructureBox(Id::from_uuid(owner)),
        }
    }
}

use crate::checks::rules::page as rules;

/// The measure of a page in words (see [`PageLayout`]).
fn page_layout(r: &Reader<'_>, m: &Quality) -> PageLayout {
    let f = &m.findings;
    let at = |p: ew_drafting::Pt| {
        let (x, y) = r.point(p);
        [x, y]
    };
    let first = |s: &[ew_drafting::geom::Seg]| s.first().map(|(a, _)| r.cell(*a)).unwrap_or_default();
    let text = |t: TextRef| {
        let (owner, rect) = r.text_owner(t, &m.labels);
        r.text(owner, rect)
    };
    let label_text = |id: ew_drafting::LabelId| text(TextRef::Label(id));
    let label_cell = |id: ew_drafting::LabelId| {
        m.labels
            .iter()
            .find(|s| s.id == id)
            .map(|s| r.cell(s.rect.centre()))
            .unwrap_or_default()
    };
    let step = i64::from(TICKS_PER_STEP);
    PageLayout {
        folio: r.tables.folio.clone(),
        faults: m.faults,
        unrouted: m.unrouted,
        cost: (m.cost + step / 2).div_euclid(step),
        straight: m.counts.straight,
        wires: m.counts.wires,
        detour: m.counts.detour,
        labels_moved: m.counts.labels_moved,
        touches: f
            .through_points
            .iter()
            .map(|(w, p, pt)| LayoutTouch {
                connection: r.connection(*w),
                point: match p {
                    Passed::Pin(pin) => r
                        .tables
                        .cps
                        .iter()
                        .find(|cp| cp.id == pin.0)
                        .map(|cp| cp_text(r.q, cp))
                        .unwrap_or_default(),
                    Passed::Junction(_) => "the junction".to_owned(),
                },
                at: at(*pt),
                cell: r.cell(*pt),
            })
            .collect(),
        overlaps: f
            .on_wires
            .iter()
            .map(|([a, b], s)| LayoutPair {
                connection: r.connection(*a),
                other: r.connection(*b),
                stretches: r.stretches(s),
                cell: first(s),
            })
            .collect(),
        through_symbols: f
            .through_parts
            .iter()
            .map(|(w, p, s)| LayoutThrough {
                connection: r.connection(*w),
                symbol: r.symbol(p.0),
                stretches: r.stretches(s),
                cell: first(s),
            })
            .collect(),
        four_way_junctions: f
            .four_way
            .iter()
            .map(|(_, arms, pt)| LayoutJunction {
                arms: *arms,
                at: at(*pt),
                cell: r.cell(*pt),
            })
            .collect(),
        false_joints: f
            .false_joints
            .iter()
            .map(|([a, b], pt)| LayoutCrossing {
                connection: r.connection(*a),
                other: r.connection(*b),
                at: at(*pt),
                cell: r.cell(*pt),
            })
            .collect(),
        parts_on_parts: f
            .parts_on_parts
            .iter()
            .map(|(p, o)| LayoutParts {
                symbol: r.symbol(p.0),
                other: o.part().map(|o| r.symbol(o.0)).unwrap_or_default(),
            })
            .collect(),
        through_texts: f
            .across_texts
            .iter()
            .map(|(w, t, s)| LayoutThrough {
                connection: r.connection(*w),
                symbol: r.text_owner_words(r.text_owner(*t, &m.labels).0),
                stretches: r.stretches(s),
                cell: first(s),
            })
            .collect(),
        texts_on_texts: f
            .texts_on_texts
            .iter()
            .map(|(l, t)| {
                let ((a, a_rect), (b, b_rect)) = (r.text_owner(*l, &m.labels), r.text_owner(*t, &m.labels));
                LayoutTexts {
                    text: r.text_met(a, a_rect, b_rect),
                    other: r.text_met(b, b_rect, a_rect),
                    cell: r.cell(a_rect.centre()),
                }
            })
            .collect(),
        texts_on_symbols: f
            .texts_on_parts
            .iter()
            .map(|(l, p)| LayoutTexts {
                text: label_text(*l),
                other: r.symbol(p.0),
                cell: label_cell(*l),
            })
            .collect(),
        texts_outside: f.texts_outside.iter().map(|l| label_text(*l)).collect(),
        texts_too_long: (f.texts_cramped.iter())
            .map(|t| {
                let (owner, rect) = r.text_owner(*t, &m.labels);
                LayoutTexts {
                    text: r.text(owner, rect),
                    other: r.symbol(owner),
                    cell: r.cell(rect.centre()),
                }
            })
            .collect(),
        crossings: f
            .crossings
            .iter()
            .map(|([a, b], pt)| LayoutCrossing {
                connection: r.connection(*a),
                other: r.connection(*b),
                at: at(*pt),
                cell: r.cell(*pt),
            })
            .collect(),
        bends: f
            .bends
            .iter()
            .map(|(w, n)| LayoutBends {
                connection: r.connection(*w),
                bends: *n,
            })
            .collect(),
        turn_backs: f
            .turn_backs
            .iter()
            .map(|(w, n)| LayoutBends {
                connection: r.connection(*w),
                bends: *n,
            })
            .collect(),
    }
}

/// The layout rules' findings on the page of `tables`, worded by `ew-checks`, from the one measure: F2 (a touched
/// terminal CP left to EW-TERM-006), F3 to F7, C4, C5 (a text on a text, a text on a symbol) and EW-CORE-073 for
/// each wire without a route between two different points.
fn layout_findings(r: &Reader<'_>, m: &Quality, out: &mut Vec<crate::checks::Finding>) {
    let (q, tables, page) = (r.q, r.tables, r.page());
    let f = &m.findings;
    let words: Vec<(Uuid, crate::checks::rules::Named)> = tables
        .connections
        .iter()
        .map(|c| (c.id, connection_text(q, tables, c.id)))
        .collect();
    let no_words = crate::checks::rules::Named::from(String::new());
    let wire = |id: Uuid| rules::LayoutWire {
        id: Id::from_uuid(id),
        words: words.iter().find(|(c, _)| *c == id).map_or(&no_words, |(_, w)| w),
        tube: tables.connections.iter().any(|c| c.id == id && c.kind == "fluid"),
    };
    for (w, p, pt) in &f.through_points {
        match p {
            Passed::Pin(pin) => {
                let Some(cp) = tables.cps.iter().find(|cp| cp.id == pin.0) else {
                    continue;
                };
                let terminal = q
                    .functions()
                    .get(Id::from_uuid(cp.function))
                    .and_then(|f| f.device)
                    .and_then(|d| q.devices().get(d))
                    .is_some_and(|d| d.aspects.terminal.is_some());
                if terminal {
                    continue;
                }
                let label = cp_text(q, cp);
                let point = rules::PassedPoint::Cp {
                    function: Id::from_uuid(cp.function),
                    idx: cp.idx,
                    label: &label,
                };
                out.push(rules::wire_through_cp(page, wire(w.0), point));
            }
            Passed::Junction(j) => {
                let cell = r.cell(*pt);
                let point = rules::PassedPoint::Junction {
                    id: Id::from_uuid(j.0),
                    cell: &cell,
                };
                out.push(rules::wire_through_cp(page, wire(w.0), point));
            }
        }
    }
    for ([a, b], _) in &f.on_wires {
        out.push(rules::wire_along_wire(page, &tables.folio, wire(a.0), wire(b.0)));
    }
    for (w, p, _) in &f.through_parts {
        let mut device = String::new();
        let symbol = r.symbol_name(p.0, &mut device);
        out.push(rules::wire_through_symbol(
            page,
            wire(w.0),
            Id::from_uuid(p.0),
            symbol,
        ));
    }
    for (w, t, s) in &f.across_texts {
        let (owner, rect) = r.text_owner(*t, &m.labels);
        // The run the first stretch inside runs through, else the owner's first.
        let rect = s
            .first()
            .map_or(rect, |(a, b)| ew_drafting::Rect::new(*a, *b).grown(1));
        let text = r.text(owner, rect);
        let mut words = crate::checks::rules::Named::from(String::new());
        out.push(rules::wire_through_text(
            page,
            wire(w.0),
            r.owner(owner, &mut words),
            &text,
        ));
    }
    for (j, _, pt) in &f.four_way {
        out.push(rules::four_way_junction(
            page,
            &tables.folio,
            Id::from_uuid(j.0),
            &r.cell(*pt),
        ));
    }
    for ([a, b], pt) in &f.false_joints {
        out.push(rules::wires_meet(
            page,
            &tables.folio,
            wire(a.0),
            wire(b.0),
            &r.cell(*pt),
        ));
    }
    for (p, o) in &f.parts_on_parts {
        let (mut a, mut b) = (String::new(), String::new());
        if let ew_drafting::LiesOn::Pin(o, pins) = o {
            let [this, other] = pins.map(|pin| tables.cps.iter().find(|cp| cp.id == pin.0));
            let (Some(this), Some(other)) = (this, other) else {
                continue;
            };
            out.push(rules::pin_on_pin(
                page,
                &tables.folio,
                (Id::from_uuid(p.0), r.pin_name(p.0, this, &mut a)),
                (Id::from_uuid(o.0), r.pin_name(o.0, other, &mut b)),
                this.fluid && other.fluid,
            ));
            continue;
        }
        let mut this = (Id::from_uuid(p.0), r.symbol_name(p.0, &mut a));
        let mut other = o.part().map(|o| (Id::from_uuid(o.0), r.symbol_name(o.0, &mut b)));
        // A sensor's mark leads, so that the sentence tells the person to drag it.
        if let Some(o) = other.as_mut()
            && matches!(o.1, rules::SymbolName::SensorMark(_))
            && !matches!(this.1, rules::SymbolName::SensorMark(_))
        {
            std::mem::swap(&mut this, o);
        }
        out.push(rules::part_on_part(page, &tables.folio, this, other));
    }
    let label = |id: ew_drafting::LabelId| m.labels.iter().find(|s| s.id == id).map(|s| s.rect);
    for (l, t) in &f.texts_on_texts {
        let (text_owner, rect) = r.text_owner(*l, &m.labels);
        let (other_owner, other_rect) = r.text_owner(*t, &m.labels);
        let text = r.text_met(text_owner, rect, other_rect);
        let other = r.text_met(other_owner, other_rect, rect);
        let mut words = crate::checks::rules::Named::from(String::new());
        let owner = r.owner(text_owner, &mut words);
        out.push(rules::text_on_text(
            page,
            &tables.folio,
            owner,
            &text,
            &other,
            &r.cell(rect.centre()),
        ));
    }
    for (l, p) in &f.texts_on_parts {
        let Some(rect) = label(*l) else { continue };
        let text = r.text(l.owner, rect);
        let (mut words, mut device) = (crate::checks::rules::Named::from(String::new()), String::new());
        let owner = r.owner(l.owner, &mut words);
        let part = (Id::from_uuid(p.0), r.symbol_name(p.0, &mut device));
        out.push(rules::text_on_part(
            page,
            &tables.folio,
            owner,
            &text,
            part,
            &r.cell(rect.centre()),
        ));
    }
    for t in &f.texts_cramped {
        let (owner, rect) = r.text_owner(*t, &m.labels);
        out.push(rules::text_too_long(
            page,
            &tables.folio,
            Id::from_uuid(owner),
            (&r.symbol(owner), &r.text(owner, rect)),
            &r.cell(rect.centre()),
        ));
    }
    for c in &tables.connections {
        if !c.stored_route && c.polyline.len() >= 2 && c.polyline.first() != c.polyline.last() {
            out.push(rules::unrouted_wire(page, wire(c.id)));
        }
    }
}

/// The measure of the page of `tables` and what names its findings.
fn measured<'a>(q: &'a Q, page_ref: PageRef, tables: &'a PageTables) -> (Reader<'a>, Quality) {
    let quality = ew_drafting::measure(&draft(q, page_ref));
    (reader(q, page_ref, tables), quality)
}

/// What names the findings of the page of `tables`.
fn reader<'a>(q: &'a Q, page_ref: PageRef, tables: &'a PageTables) -> Reader<'a> {
    Reader {
        q,
        page_ref,
        tables,
        grid: crate::routing::Ticks::new(tables.grid).grid(),
        runs: std::cell::OnceCell::new(),
    }
}

/// How many faults Check project names in what the drawn page `page` draws (docs/design/06a-by-hand.md §6.1 rule
/// 7): the layout rules' findings but for a wire without a route and a text its cell is too small for, and those of
/// EW-TERM-006, which names a wire through a terminal's pins. 0 for a page the project does not hold.
pub(super) fn page_faults(q: &Q, page: Id<ew_schema::Page>) -> usize {
    use crate::checks::Rule as _;
    let tables = (q.pages().get(page)).and_then(|p| PageTables::of(q, &ew_derive::folio_label(p)));
    let Some(tables) = tables else { return 0 };
    let (reader, quality) = measured(q, PageRef::Drawn(page), &tables);
    let mut found = Vec::new();
    layout_findings(&reader, &quality, &mut found);
    found.retain(|f| ![rules::UNROUTED_WIRE.id, rules::TEXT_TOO_LONG.id].contains(&f.rule));
    let at_terminals = crate::checks::rules::term::TerminalOnUnjoinedWire;
    found.len() + at_terminals.run(q, &crate::checks::Scope::Page(page)).len()
}

impl Session {
    /// The layout rules' findings of every schematic page (EW-CORE-067 to -070, -072 and -073) for a run of `scheme`
    /// in `mode`, measured only when the run evaluates one of them; the run applies the severities and the waivers as
    /// [`Evidence::layout`](crate::checks::Evidence::layout) says.
    pub(crate) fn layout_evidence(
        &self,
        q: &Q,
        scheme: &crate::checks::Scheme,
        mode: crate::checks::CheckMode,
    ) -> Vec<crate::checks::Finding> {
        use crate::checks::rules::page as rules;
        let layout = [
            &rules::WIRE_THROUGH_CP,
            &rules::WIRE_ALONG_WIRE,
            &rules::WIRE_THROUGH_SYMBOL,
            &rules::WIRE_THROUGH_TEXT,
            &rules::FOUR_WAY_JUNCTION,
            &rules::UNROUTED_WIRE,
            &rules::WIRES_MEET,
            &rules::TEXT_ON_TEXT,
            &rules::TEXT_ON_PART,
            &rules::PART_ON_PART,
            &rules::TEXT_TOO_LONG,
        ];
        let mut found = Vec::new();
        if !layout.iter().any(|l| scheme.enabled(l, mode)) {
            return found;
        }
        for folio in self.schematic_folios() {
            if let (Some(tables), Ok(page)) = (self.page_tables(&folio), entry_of(q, &folio)) {
                let (reader, quality) = measured(q, page, &tables);
                layout_findings(&reader, &quality, &mut found);
            }
        }
        found
    }

    /// The folios of every drawn page but the panel-layout pages, in page order: the pages `ew layout` measures and
    /// `ew route` routes by default.
    pub fn schematic_folios(&self) -> Vec<String> {
        self.query()
            .get::<PageOrder>(())
            .entries
            .iter()
            .filter(|e| matches!(e.page, PageRef::Drawn(_)) && e.kind != PageType::PanelLayout)
            .map(|e| e.folio.clone())
            .collect()
    }

    /// The connection `id` of the page labelled `folio` named by its ends, as `ew layout` names it
    /// (`E55:PE → PE-1.1`); `None` for an unknown folio or a connection the page does not draw.
    pub fn connection_words(&self, folio: &str, id: Uuid) -> Option<crate::Text> {
        let tables = self.page_tables(folio)?;
        connection_words_text(&self.query(), &tables, id)
    }

    /// The page labelled `folio` as the layout sees it ([`DraftPage`], docs/design/06a-drafting.md §2.2); `None` for an
    /// unknown folio or a page that is not drawn.
    pub fn page_draft(&self, folio: &str) -> Option<DraftPage> {
        // A page that is not drawn has no tables.
        self.page_tables(folio)?;
        let q = self.query();
        let page = entry_of(&q, folio).ok()?;
        Some(draft(&q, page))
    }

    /// Where the symbols of `cmd`, a `rep.move` onto another page without a `delta` of its own, stand there: clear of
    /// what that page draws, as near as can be to where they stood ([`ew_drafting::landing()`],
    /// docs/design/06a-drafting.md §6), with the interruption points, texts and wires the move takes there, and where
    /// their devices keep their location: across no outline of a structure box, and within one only where it is theirs.
    /// `None` where the boxes of another location leave them no place at all.
    pub fn landing(&mut self, cmd: &MoveReps) -> Option<Landing> {
        let stay = |clear| Landing {
            delta: Pt2::ORIGIN,
            clear,
        };
        let (Some(first), Some(page)) = (cmd.reps.first(), cmd.page) else {
            return Some(stay(true));
        };
        let mut alone = cmd.clone();
        if let Some(keep) = &mut alone.keep {
            keep.alone = true;
        }
        // A move that is refused has its reason in its own preview.
        let Ok(preview) = self.preview(&alone) else {
            return Some(stay(true));
        };
        let before = self.query();
        let mut on = draft(&before, PageRef::Drawn(page));
        let candidate = self.query_over(preview.candidate());
        let group = arrived(&on, draft(&candidate, PageRef::Drawn(page)));
        let fences = Fences::of(&before, &candidate, page, &cmd.reps);
        let ticks = crate::routing::Ticks::of(before.pages().get(page)?.grid);
        on.keep_out.extend(fences.outlines(ticks));
        let place = |group: &DraftPage, on_page| {
            ew_drafting::landing(&on, group, |by| {
                let (x, y) = ticks.move_nm(by);
                fences.keep(Pt2::new(Nm(x), Nm(y)), on_page)
            })
        };
        // Where the marks of their cables have room as well; where no place has it, where the symbols have.
        let mut bare = group.clone();
        bare.marks.clear();
        bare.labels
            .retain(|l| !matches!(l.owner, ew_drafting::Owner::Mark(_)));
        bare.fixed_texts
            .retain(|t| !group.marks.iter().any(|m| m.id.0 == t.owner));
        let marked = (!group.marks.is_empty()).then(|| place(&group, false)).flatten();
        // A page of another location gives its own to what takes it from its page, unless a box on it holds theirs.
        let (by, clear) = marked
            .filter(|(_, clear)| *clear)
            .or_else(|| place(&bare, false))
            .or_else(|| place(&bare, true))?;
        // The whole steps as a displacement of the first symbol from grid point to grid point: `rep.move` puts the
        // others on the grid points they come nearest to.
        let anchor = || {
            let rep = before.reps().get(*first)?;
            let grid = before.pages().get(page)?.grid;
            let on_grid = |p: Pt2| {
                Pt2::new(grid.snap_point(p.x)?, grid.snap_point(p.y)?)
                    .eq(&p)
                    .then_some(p)
            };
            let at = on_grid(rep.pos).or_else(|| {
                let (symbol, _) = ew_derive::drawn(&before, rep)?;
                (ew_derive::rep_drawn_cps(rep, &symbol).iter())
                    .filter_map(|c| ew_derive::cp_point(&before, c.function, c.idx, rep.page))
                    .find_map(on_grid)
            })?;
            let step = |v: Nm, by: i32| {
                let to = grid.at(grid.snap(v).checked_add(i64::from(by / TICKS_PER_STEP))?)?;
                Some(Nm(to.0 - v.0))
            };
            Some(Pt2::new(step(at.x, by.x)?, step(at.y, by.y)?))
        };
        Some(anchor().map_or(stay(false), |delta| Landing { delta, clear }))
    }

    /// The person's wire annotations on `page` (wire markers that are no cable's mark), each with the connections it
    /// lists: used by Cut to report wires that leave a staying annotation (doc 06 §3.6).
    pub fn wire_annotations(&self, page: Uuid) -> Vec<(Uuid, Vec<Uuid>)> {
        let q = self.query();
        q.idx()
            .page_items_by_page(Id::from_uuid(page))
            .filter_map(|id| {
                let item = q.page_items().get(id)?;
                let m = item.kind.wire_marker()?;
                ew_derive::cable_mark(&q, item)
                    .is_none()
                    .then(|| (id.as_uuid(), m.connections.iter().map(|c| c.as_uuid()).collect()))
            })
            .collect()
    }

    /// How many of the page items and structure boxes `ids` still stand on `page` after `preview`: what a cross-page
    /// move actually leaves behind (an annotation whose wires all move, a cable's mark and a symbol's bound text go
    /// with their symbols).
    pub fn items_staying(&self, preview: &ew_commands::Preview, page: Uuid, ids: &[Uuid]) -> usize {
        let page = Id::from_uuid(page);
        let q = self.query_over(preview.candidate());
        ids.iter()
            .filter(|id| {
                q.page_items()
                    .get(Id::from_uuid(**id))
                    .is_some_and(|i| i.page == page)
                    || q.structure_boxes()
                        .get(Id::from_uuid(**id))
                        .is_some_and(|b| b.page == page)
            })
            .count()
    }

    /// The devices whose location `preview` changes, those of one change together: what a move says of them. A device
    /// that takes its location from its parent or its strip is not named beside it.
    pub fn relocated(&self, preview: &ew_commands::Preview) -> Vec<Relocated> {
        let (before, after) = (self.query(), self.query_over(preview.candidate()));
        let mut out: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for device in before.devices().ids() {
            let [was, is] = [&before, &after].map(|q| q.get::<ew_derive::StructureOf>(device));
            let parent = |s: &ew_derive::ResolvedStructure| {
                (s.slots.get(&Aspect::Location)).is_some_and(|s| s.source == ew_derive::SlotSource::Parent)
            };
            if after.devices().get(device).is_none()
                || was.node(Aspect::Location) == is.node(Aspect::Location)
                || parent(&was)
                || parent(&is)
            {
                continue;
            }
            let [from, to] =
                [was, is].map(|s| s.render_aspect(Aspect::Location, &ew_rds::RdsSyntax::default()));
            (out.entry((from, to)).or_default()).push(ew_derive::short_tag(&before, device));
        }
        out.into_iter()
            .map(|((from, to), mut devices)| {
                devices.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
                Relocated { devices, from, to }
            })
            .collect()
    }

    /// The drawing area of the page labelled `folio` as the router reads it ([`Session::page_draft`]), in page nm:
    /// its corners `[[x0, y0], [x1, y1]]`.
    pub fn page_area_nm(&self, folio: &str) -> Option<[[i64; 2]; 2]> {
        let tables = self.page_tables(folio)?;
        let area = self.page_draft(folio)?.area;
        let ticks = crate::routing::Ticks::new(tables.grid);
        Some([
            [ticks.nm(area.x0), ticks.nm(area.y0)],
            [ticks.nm(area.x1), ticks.nm(area.y1)],
        ])
    }

    /// The layout measure of the page labelled `folio` ([`ew_drafting::measure`]), or with `None` of every drawn page
    /// but the panel-layout pages, in page order, each named in words ([`PageLayout`]), as the layout rules read it.
    ///
    /// # Errors
    ///
    /// [`LayoutError::NoFolio`] when no page has the folio, [`LayoutError::NotDrawn`] when it names a section divider
    /// or a generated page.
    pub fn layout_report(&self, folio: Option<&str>) -> Result<Vec<PageLayout>, LayoutError> {
        let q = self.query();
        let folios: Vec<String> = match folio {
            Some(f) => {
                entry_of(&q, f)?;
                vec![f.to_owned()]
            }
            None => self.schematic_folios(),
        };
        let mut out = Vec::new();
        for f in folios {
            let tables = self
                .page_tables(&f)
                .ok_or_else(|| LayoutError::NotDrawn(f.clone()))?;
            let page = entry_of(&q, &f)?;
            let (reader, quality) = measured(&q, page, &tables);
            out.push(page_layout(&reader, &quality));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cable mark's tag that lies on its core's name is named as the tag, and the core's name as itself; a stretch of
    /// wire is given the line it crosses.
    #[test]
    fn a_text_is_named_by_the_run_that_fits_its_box() {
        let (mark, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let run = |owner, b, text: &str| (owner, b, text.to_owned());
        let runs = [
            run(other, [0, 0, 60, 20], "3X0.25"),
            run(mark, [30, 4, 44, 18], "BU"),
            run(mark, [0, 0, 60, 20], "-104W4"),
            run(mark, [0, 24, 40, 40], "3X0.25"),
        ];
        assert_eq!(text_in(&runs, mark, [-1, -1, 61, 21]), Some("-104W4"));
        assert_eq!(text_in(&runs, mark, [29, 3, 45, 19]), Some("BU"));
        assert_eq!(text_in(&runs, mark, [9, 23, 13, 41]), Some("3X0.25"));
    }
}
