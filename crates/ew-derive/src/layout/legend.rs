// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout legend of a mounting surface (doc 12 §5.4), the surface a panel page shows, and the
//! legend order of carriers that the BOM's carrier lines share (part 4).
//!
//! These are plain functions over the tracked reads of `q`, not memo families: the legend is read by one report kind
//! (`enclosure_legend`, whose rows are memoised per block by `ew-reports`), and the page's surface by the BOM's
//! folio column. Nothing here is stored: positions, the order and every cell are derived each time, so placing a
//! device renumbers the rows after it (doc 12 §5.4).

use std::cmp::Reverse;

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{
    Carrier, CarrierKind, Device, Enclosure, LayoutSpace, LibCopy, MountingSurface, Page, PageItemKind,
    PageType, Part, PartRef, Placement, ReportBlock, Section, StructureNode, SurfaceKind,
};
use ew_units::Dec3;

use super::accessories::GroupAccessories;
use super::queries::{CarrierGeometry, StripItemKind, StripLayout, realisation};
use crate::tag::DeviceTag;
use crate::{Q, StructurePath};

/// Nanometres per millimetre: a length in nm over this is the `Dec3` thousandths of metres.
const NM_PER_MM: i128 = 1_000_000;

/// A length in nanometres as metres exact to the millimetre (`Dec3`, thousandths): rounded half up (lengths are not
/// negative; a negative input rounds half away from zero), saturating at the `Dec3` limits.
pub fn metres_of_nm(nm: i128) -> Dec3 {
    let mm = ew_units::arith::div_round_ties_away(nm, NM_PER_MM);
    Dec3(i64::try_from(mm).unwrap_or(if mm < 0 { i64::MIN } else { i64::MAX }))
}

/// A location as a designation prints it: `+` and its path's codes (`+J-E-2416`); empty for a missing node.
pub fn location_text(q: &Q, node: Id<StructureNode>) -> String {
    let path = q.get::<StructurePath>(node);
    if path.codes.is_empty() {
        return String::new();
    }
    format!("+{}", path.codes.join("+"))
}

/// A layout space as a sentence names its cabinet: its name, else its location (`+CAB`); empty for a missing space.
pub fn cabinet_name(q: &Q, space: Id<LayoutSpace>) -> String {
    let Some(s) = q.table::<LayoutSpace>().get(space) else {
        return String::new();
    };
    match &s.name {
        Some(n) => n.as_str().to_owned(),
        None => location_text(q, s.location),
    }
}

// ---------------------------------------------------------------------------------------------------------
// The surface of a panel page

/// `page_surface(page)`: the mounting surface a panel-layout page shows: the surface of its first `surface_view` item by
/// ID (a page holds at most one; a file with more draws the first, as `ew-api`'s `page_surface_view` does). `None` for a
/// missing page, a page of another kind and a page without a view.
pub fn page_surface(q: &Q, page: Id<Page>) -> Option<Id<MountingSurface>> {
    let p = q.pages().get(page)?;
    if p.kind != PageType::PanelLayout {
        return None;
    }
    let items = q.page_items();
    let mut ids: Vec<_> = q.idx().page_items_by_page(page).collect();
    ids.sort();
    ids.into_iter().find_map(|id| match &items.get(id)?.kind {
        PageItemKind::SurfaceView(v) => Some(v.surface),
        _ => None,
    })
}

/// The panel-layout pages whose surface view shows `surface` ([`page_surface`]), in ID order.
pub fn surface_pages(q: &Q, surface: Id<MountingSurface>) -> Vec<Id<Page>> {
    q.pages()
        .iter()
        .filter(|(_, p)| p.kind == PageType::PanelLayout)
        .map(|(id, _)| id)
        .filter(|id| page_surface(q, *id) == Some(surface))
        .collect()
}

/// The layout page a legend list follows (doc 12 §5.4): a legend belongs to the plate its layout page shows, so it
/// follows the first page in page order that shows that plate (its folios are that page's sub-pages, its title names
/// it); the page it names where that page shows no plate. `None` for a block that names no layout page, or one that
/// is gone.
pub fn legend_layout_page(q: &Q, block: &ReportBlock) -> Option<Id<Page>> {
    let named = block.layout_page.filter(|p| q.pages().contains(*p))?;
    let Some(surface) = page_surface(q, named) else {
        return Some(named);
    };
    let order = q.get::<crate::DrawnPageOrder>(());
    surface_pages(q, surface).into_iter().min_by_key(|p| {
        (
            order.position(crate::PageRef::Drawn(*p)).unwrap_or(usize::MAX),
            *p,
        )
    })
}

/// The first folio and the section a report block's pages stand at (doc 09 §2.2): a legend list's are those of the
/// layout page it follows ([`legend_layout_page`]), whose sub-pages its pages are (it holds none of its own); another
/// block's are its own. A legend list whose layout page is gone has neither.
pub fn block_folio(q: &Q, block: &ReportBlock) -> (Option<u32>, Option<Id<Section>>) {
    if block.layout_page.is_none() {
        return (block.first_folio, block.section);
    }
    legend_layout_page(q, block)
        .and_then(|p| q.pages().get(p))
        .map_or((None, None), |p| (Some(p.folio.number), p.folio.section))
}

// ---------------------------------------------------------------------------------------------------------
// The legend order of carriers

/// The rank of a carrier kind in the legend: rails, then ducts, then a kind of a newer format.
fn kind_rank(kind: &CarrierKind) -> u8 {
    match kind {
        CarrierKind::Rail => 0,
        CarrierKind::Duct => 1,
        CarrierKind::Unknown(_) => 2,
    }
}

/// The sort key of a carrier in the legend: rails, then ducts (then a kind of a newer format), each top to bottom
/// then left to right by `path[0]` (`v` descending, then `u`), a carrier without a path after those with one, the ID
/// breaking a tie.
pub type CarrierOrder = (u8, bool, Reverse<i64>, i64, Id<Carrier>);

/// The legend sort key of `carrier` (see [`CarrierOrder`]).
pub fn carrier_order(id: Id<Carrier>, carrier: &Carrier) -> CarrierOrder {
    let rank = kind_rank(&carrier.kind);
    match carrier.path.first() {
        Some(p) => (rank, false, Reverse(p.y.0), p.x.0, id),
        None => (rank, true, Reverse(0), 0, id),
    }
}

/// The carriers of a surface in legend order.
pub fn carriers_in_order(q: &Q, surface: Id<MountingSurface>) -> Vec<Id<Carrier>> {
    let carriers = q.table::<Carrier>();
    let mut out: Vec<(CarrierOrder, Id<Carrier>)> = q
        .idx()
        .carriers_of_surface(surface)
        .filter_map(|c| carriers.get(c).map(|rec| (carrier_order(c, rec), c)))
        .collect();
    out.sort();
    out.into_iter().map(|(_, c)| c).collect()
}

/// The kind word of a carrier label.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CarrierLabelKind {
    /// "Rail".
    Rail,
    /// "Duct".
    Duct,
}

/// A carrier's derived label: its kind and its number among the surface's carriers of that kind, from 1
/// in legend order ([`carrier_order`]). Never stored: a new carrier may renumber the others, like legend positions.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CarrierLabel {
    /// Rail or duct.
    pub kind: CarrierLabelKind,
    /// 1 … n per kind.
    pub n: u32,
}

/// `carrier_labels(surface)`: the surface's rails and ducts in legend order ([`carriers_in_order`]: rails,
/// then ducts, each top to bottom then left to right by `path[0]`), each kind numbered from 1. A carrier of a kind this
/// build does not know gets no label (it carries no placements): three rails and five ducts are Rail 1 … 3
/// and Duct 1 … 5.
pub fn carrier_labels(q: &Q, surface: Id<MountingSurface>) -> Vec<(Id<Carrier>, CarrierLabel)> {
    let carriers = q.table::<Carrier>();
    let (mut rails, mut ducts) = (0u32, 0u32);
    carriers_in_order(q, surface)
        .into_iter()
        .filter_map(|c| {
            let (kind, n) = match carriers.get(c)?.kind {
                CarrierKind::Rail => {
                    rails = rails.saturating_add(1);
                    (CarrierLabelKind::Rail, rails)
                }
                CarrierKind::Duct => {
                    ducts = ducts.saturating_add(1);
                    (CarrierLabelKind::Duct, ducts)
                }
                CarrierKind::Unknown(_) => return None,
            };
            Some((c, CarrierLabel { kind, n }))
        })
        .collect()
}

/// The label of one carrier ([`carrier_labels`] of its surface); `None` for a missing carrier or one of an unknown
/// kind.
pub fn carrier_label(q: &Q, carrier: Id<Carrier>) -> Option<CarrierLabel> {
    let surface = q.table::<Carrier>().get(carrier)?.surface;
    carrier_labels(q, surface)
        .into_iter()
        .find(|(c, _)| *c == carrier)
        .map(|(_, l)| l)
}

/// The lengths in nanometres of the pieces a carrier is cut into ([`crate::layout::CarrierGeom::pieces`]), in the order
/// they lie in along it: a duct's as others cross or meet it, a rail's one. `None` where [`carrier_length`] is.
pub fn carrier_pieces(q: &Q, carrier: Id<Carrier>) -> Option<Vec<i128>> {
    let geom = q.get::<CarrierGeometry>(carrier);
    let geom = geom.as_ref().as_ref()?;
    let whole = geom.length?;
    let of = |a: ew_units::Nm, b: ew_units::Nm| (i128::from(b.0) - i128::from(a.0)).abs();
    let pieces: Vec<i128> = (geom.pieces.iter())
        .map(|[a, b]| of(a.x, b.x) + of(a.y, b.y))
        .collect();
    // A duct that others cover whole has no piece left: it is told by its length, 0.
    Some(if pieces.is_empty() { vec![whole] } else { pieces })
}

/// The length in nanometres of all a carrier's pieces together (`carrier_geometry`), what its metres count; `None` for an
/// invalid path or a kind of a newer format (EW-LAY-010 reports it).
pub fn carrier_length(q: &Q, carrier: Id<Carrier>) -> Option<i128> {
    q.get::<CarrierGeometry>(carrier).as_ref().as_ref()?.length
}

// ---------------------------------------------------------------------------------------------------------
// layout_legend(surface)

/// What a legend row lists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LegendItem {
    /// The enclosure the surface belongs to (its device: -UC1).
    Enclosure(Id<Enclosure>),
    /// The mounting surface itself (its device: the plate -UC1-U1).
    Surface(Id<MountingSurface>),
    /// A carrier (a rail or a duct): what a shop cuts, one row each.
    Carrier(Id<Carrier>),
    /// A placement on one of the surface's carriers or on the surface itself.
    Placement(Id<Placement>),
    /// An added part fitted on a cabinet owner (device, enclosure, plate, strip or terminal) without a placement of
    /// its own (its owner device and row index).
    AddedPart(Id<Device>, u32),
    /// A cable's gland placed in the surface (doc 12 §3.9): its device the cable, its part the gland.
    Gland(Id<ew_schema::SurfaceFeature>),
    /// The layout-only accessories of one part (doc 12 §5.4): the derived end brackets on the surface's rails and
    /// what its carriers' parts bring with them (a duct's cover); one row per part (and variant), quantity the number of
    /// brackets plus the carriers' accessories.
    Accessory(PartRef),
}

/// One row of [`layout_legend`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LegendRow {
    /// The position, 1 … n, derived.
    pub pos: u32,
    /// What the row lists.
    pub item: LegendItem,
    /// The device whose designation the DT cell prints; `None` for a carrier (carriers have no designation member),
    /// for a bracket row and for a surface without a device.
    pub device: Option<Id<Device>>,
    /// The part: the enclosure part of the enclosure device, the plate part of the surface, the carrier's part, the
    /// part a placement stands for (`realisation`; `None` for a strip and the device's own place without a part), the
    /// bracket part.
    pub part: Option<PartRef>,
    /// The quantity: a carrier's path length in metres exact to the millimetre (`None` without a derivable length),
    /// a bracket row's number of brackets, one for every other row.
    pub qty: Option<Dec3>,
}

/// Whether `surface` carries any placement (on its carriers or on the surface itself) whose device is not fitted
/// (`!crate::is_fitted`). The layout legend prints its reading line for dashed outlines in brackets only when true.
pub fn surface_has_not_fitted(q: &Q, surface: Id<MountingSurface>) -> bool {
    let placements = q.table::<Placement>();
    let has = |p: Id<Placement>| {
        placements
            .get(p)
            .is_some_and(|pl| !crate::is_fitted(q, pl.device))
    };
    q.idx()
        .carriers_of_surface(surface)
        .any(|c| q.idx().placements_by_carrier(c).any(has))
        || q.idx().placements_on_surface(surface).any(has)
}

/// `layout_legend(surface)`: the legend of one mounting surface (doc 12 §5.4, FR-LAY-012), in order:
///
/// 1. on the plate's legend, the enclosure: its device and that device's part use with an enclosure section (else its
///    first part use);
/// 2. on the plate's legend, the plate: its device and that device's part use with a mounting-plate section (else its
///    first part use); a plate without a device lists the enclosure section's plate part when its copy is in the
///    project;
/// 3. one row per carrier, in legend order ([`carrier_order`]: rails, then ducts, each top to bottom then left to right
///    by `path[0]`), the DT empty, the path length in metres as the quantity (none without a derivable length);
/// 4. the placements on the surface's carriers and on the surface itself, by the device's full designation in natural
///    order (then the device ID and the placement ID), each with the part use it realises;
/// 5. the layout-only accessories (doc 12 §5.4's last group): one row per part (and variant) of the brackets
///    `group_accessories` derives on the surface's rails, of the `unit` accessories of the surface's carriers' parts
///    (`carrier_accessories`, a duct's cover as long as the duct), of what the parts of rows 4 and 4a bring
///    (`part_brings`, a gland's locknut) and of the accessories that stand in the strips placed as strips in row 4
///    (`strip_layout`: an end plate, a strip's own; not in a placement of another part of the strip), so that the page
///    shows every piece the assembly list fixes on its rails; the DT empty,
///    the number of brackets plus the accessories' quantity as the quantity, by part number in natural order (then the
///    part copy's ID and the variant).
///
/// Positions are 1 … n. Free graphics are never read (FR-LAY-008). Empty for a missing surface.
pub fn layout_legend(q: &Q, surface: Id<MountingSurface>) -> Vec<LegendRow> {
    let Some(s) = q.table::<MountingSurface>().get(surface).cloned() else {
        return Vec::new();
    };
    let devices = q.devices();
    let parts = q.table::<LibCopy<Part>>();
    let mut rows: Vec<LegendRow> = Vec::new();
    let push = |rows: &mut Vec<LegendRow>, item, device, part, qty| {
        rows.push(LegendRow {
            pos: 0,
            item,
            device,
            part,
            qty,
        });
    };

    // The parts the rows of the placements, glands and added parts stand for: what they bring is in group 5.
    let mut placed: Vec<(Id<Device>, PartRef)> = Vec::new();
    let push_added = |rows: &mut Vec<LegendRow>,
                      placed: &mut Vec<(Id<Device>, PartRef)>,
                      owner: Id<Device>,
                      placement: Option<Id<Placement>>| {
        for (n, u) in super::fitted_added_parts(q, owner, placement)
            .into_iter()
            .enumerate()
        {
            placed.push((owner, u.part.clone()));
            let key = u
                .added
                .map_or_else(|| 0x1_0000u32 + u32::try_from(n).unwrap_or(0), u32::from);
            rows.push(LegendRow {
                pos: 0,
                item: LegendItem::AddedPart(owner, key),
                device: Some(owner),
                part: Some(u.part),
                qty: Some(u.qty),
            });
        }
    };

    // 1. The enclosure, on the plate's legend.
    let plate = s.kind == SurfaceKind::Plate;
    let enclosure = q.table::<Enclosure>().get(s.enclosure).cloned();
    let enclosure_device = enclosure.as_ref().and_then(|e| devices.get(e.device).cloned());
    if let Some(e) = enclosure.as_ref().filter(|_| plate) {
        let part = super::owner_part(q, e.device);
        push(
            &mut rows,
            LegendItem::Enclosure(e.id),
            Some(e.device),
            part,
            Some(Dec3::ONE),
        );
        push_added(&mut rows, &mut placed, e.device, None);
    }

    // 2. The surface (the plate).
    let plate_part = match s.device {
        Some(d) => super::owner_part(q, d),
        None => enclosure_device
            .as_ref()
            .and_then(|d| {
                d.parts
                    .iter()
                    .find_map(|u| parts.get(u.part.copy)?.item.sections.enclosure.clone())
            })
            .and_then(|section| section.plate)
            .map(|r| ew_ids::v5::lib_copy_id::<Part>(r.library.as_uuid(), r.item.as_uuid()))
            .filter(|p| parts.contains(*p))
            .map(PartRef::new),
    };
    if plate {
        push(
            &mut rows,
            LegendItem::Surface(surface),
            s.device,
            plate_part,
            Some(Dec3::ONE),
        );
        if let Some(d) = s.device {
            push_added(&mut rows, &mut placed, d, None);
        }
    }

    // 3. The carriers.
    let carriers = q.table::<Carrier>();
    let order = carriers_in_order(q, surface);
    for c in &order {
        let part = carriers.get(*c).and_then(|rec| rec.part.clone());
        let qty = carrier_length(q, *c).map(metres_of_nm);
        push(&mut rows, LegendItem::Carrier(*c), None, part, qty);
    }

    // 4. The placements, by DT.
    let placements = q.table::<Placement>();
    let mut on: Vec<Id<Placement>> = Vec::new();
    for c in &order {
        on.extend(q.idx().placements_by_carrier(*c));
    }
    on.extend(q.idx().placements_on_surface(surface));
    /// A placement keyed for the legend order: the natural key of its full tag, its device and its own ID.
    type Keyed = (NaturalKey, Id<Device>, Id<Placement>, Option<PartRef>);
    let mut keyed: Vec<Keyed> = on
        .into_iter()
        .filter_map(|p| {
            let pl = placements.get(p)?;
            let device = devices.get(pl.device).filter(|d| crate::is_fitted(q, d.id))?;
            let tag = q.get::<DeviceTag>(pl.device);
            let full = tag.as_ref().as_ref().map_or("", |t| t.full.as_str());
            // The part the placement stands for ([`realisation`]): the use it realises, with the variant the device names
            // for it; none for the device's own place without a part; one left without a use by the part it names.
            let part = realisation(q, device, pl).part;
            Some((natural_key(full), pl.device, p, part))
        })
        .collect();
    keyed.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    keyed.dedup_by_key(|k| k.2);
    let mut strips: Vec<Id<Device>> = Vec::new();
    for (_, device, p, part) in keyed {
        // A strip's end plates and own accessories stand in the strip placed here, not in a placement of another of
        // its parts.
        let is_strip = devices
            .get(device)
            .is_some_and(|d| super::places_strip(q, d, part.as_ref()));
        if is_strip && !strips.contains(&device) {
            strips.push(device);
        }
        placed.extend(part.clone().map(|part| (device, part)));
        push(
            &mut rows,
            LegendItem::Placement(p),
            Some(device),
            part,
            Some(Dec3::ONE),
        );
        push_added(&mut rows, &mut placed, device, Some(p));
        if is_strip {
            for t in super::strip_terminals(q, device) {
                push_added(&mut rows, &mut placed, t.id, None);
            }
        }
    }

    // 4a. The cables' glands placed in the surface, in their cables' order.
    let space = q.table::<Enclosure>().get(s.enclosure).map(|e| e.space);
    if let Some(space) = space {
        for g in q.get::<super::CableGlands>(space).iter() {
            let Some(f) = g
                .placed
                .filter(|f| q.idx().features_of_surface(surface).any(|x| x == *f))
            else {
                continue;
            };
            placed.extend(g.part.clone().ok().map(|part| (g.cable, part)));
            push(
                &mut rows,
                LegendItem::Gland(f),
                Some(g.cable),
                g.part.clone().ok(),
                Some(Dec3::ONE),
            );
        }
    }

    // 5. The layout-only accessories, one row per part: the end brackets, the carriers' accessories and what the placed
    // parts bring.
    let mut accessories: Vec<(PartRef, Dec3)> = Vec::new();
    let mut add = |part: &PartRef, qty: Dec3| match accessories.iter_mut().find(|(p, _)| p == part) {
        Some((_, n)) => *n = Dec3(n.0.saturating_add(qty.0)),
        None => accessories.push((part.clone(), qty)),
    };
    for c in &order {
        for b in q.get::<GroupAccessories>(*c).iter() {
            add(&b.part, Dec3::ONE);
        }
    }
    if let Some(d) = &enclosure_device {
        for a in crate::carrier_accessories(q, d, &order) {
            add(&a.part, a.qty);
        }
    }
    for (device, part) in &placed {
        for a in crate::part_brings(q, *device, part) {
            add(&a.part, a.qty);
        }
    }
    for strip in &strips {
        for item in q.get::<StripLayout>(*strip).iter() {
            if let (StripItemKind::Accessory(_) | StripItemKind::Own(_), Some(part)) =
                (&item.kind, &item.part)
            {
                add(part, Dec3::ONE);
            }
        }
    }
    let number = |p: &PartRef| natural_key(&crate::printed_number(q, p));
    accessories.sort_by_cached_key(|(p, _)| (number(p), p.copy, p.variant.clone()));
    for (part, qty) in accessories {
        push(
            &mut rows,
            LegendItem::Accessory(part.clone()),
            None,
            Some(part),
            Some(qty),
        );
    }

    for (i, row) in rows.iter_mut().enumerate() {
        row.pos = u32::try_from(i + 1).unwrap_or(u32::MAX);
    }
    rows
}
