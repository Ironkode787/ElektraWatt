// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cut_rows()`: everything the fitter cuts to length (doc 13 §9.3, FR-MFG-030), in five groups, one row per piece,
//! named whole: the pieces of one part (else size and colour, or material, size and colour) and one length stand
//! together, so that the fitter cuts them in one go, and no cell names more than one thing.
//!
//! - **Rails** and **Ducts**: the carriers of every mounting surface in the legend's order, by part and piece length in
//!   the order of their first carrier; a duct that others cross or meet by the pieces it is cut into ([`carrier_cuts`]),
//!   those of one length one row with their count; a duct's `unit` accessories (its cover, `carrier_accessories`, the
//!   enclosure device's choices applied) each a row beside it, cut to the same pieces.
//! - **Cables**: in natural order of the tag, the length as entered; a pre-assembled cable ([`crate::pre_assembled`]) is
//!   not cut and is left out.
//! - **Wires**: the wire records (`wire_record_set`) cut in the shop, by wire part (else size and colour) and length,
//!   each in the numbering order; a cable's core is cut with its cable and a field wire on site, both left out.
//! - **Tubes**: the tube rows (`tube_rows`), by tube part (else material, size and colour) and cut length (the length
//!   and the cut allowance at both ends), each named as its markers name it, an estimate after "≈"; after each part's
//!   pieces its order row, their total with the tubes of the part that are cut on site, rounded up to the part's order
//!   increment.
//!
//! A piece is rounded up once, here, to the project's cut increment ([`cut_to`]); a wire's length is the wire list's and
//! never rounded again. Rails and ducts come from the layout: a project without one lists none.

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{
    AnyId, Carrier, CarrierKind, ColourSpec, Csa, Device, Enclosure, LengthSource, MountingSurface, PartRef,
};
use ew_units::Dec3;

use crate::Q;
use crate::fluid_rows::TubeRows;
use crate::layout::carriers_in_order;
use crate::part_text::printed_number;
use crate::tag::short_tag;
use crate::wire_record::{WireLength, WireRecordSet};

/// The cut increment when the project sets none (doc 13 §9.3): 5 mm.
pub const CUT_INCREMENT: ew_units::Nm = ew_units::Nm(5_000_000);

/// A length in nanometres rounded up to the project's cut increment (`workshop.cut_increment`, else 5 mm, doc 13 §9.3);
/// a length of zero or less as it is.
pub fn cut_to(q: &Q, nm: i128) -> i128 {
    let step = q
        .project()
        .settings
        .workshop
        .cut_increment
        .map(|n| i128::from(n.0))
        .filter(|n| *n > 0)
        .unwrap_or(i128::from(CUT_INCREMENT.0));
    if nm <= 0 {
        return nm;
    }
    nm.saturating_add(step - 1) / step * step
}

/// What a rail or a duct is cut to: the lengths of its pieces, each rounded up ([`cut_to`]) and once, in the order they
/// lie in along it, with how many there are of it. Empty for a carrier whose line gives no length.
pub fn carrier_cuts(q: &Q, carrier: Id<Carrier>) -> Vec<(i128, u32)> {
    let mut out: Vec<(i128, u32)> = Vec::new();
    for piece in crate::layout::carrier_pieces(q, carrier).unwrap_or_default() {
        let length = cut_to(q, piece);
        match out.iter_mut().find(|(l, _)| *l == length) {
            Some((_, n)) => *n += 1,
            None => out.push((length, 1)),
        }
    }
    out
}

/// The five groups of the cut list, in its order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum CutGroup {
    /// The rails.
    Rails,
    /// The ducts and their covers.
    Ducts,
    /// The cables.
    Cables,
    /// The wires cut in the shop.
    Wires,
    /// The tubes.
    Tubes,
}

/// What a cut piece is cut from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CutWhat {
    /// A part: a rail's, a duct's or its cover's, a cable's, a wire's, a tube's.
    Part(PartRef),
    /// A wire without a part: its size and colour.
    Wire {
        /// The size.
        csa: Option<Csa>,
        /// The colour.
        colour: Option<ColourSpec>,
    },
    /// A tube without a part: its material, size and colour as the tube list prints them.
    Tube {
        /// The material's code (`PU`).
        material: String,
        /// The size (`6×4`).
        size: String,
        /// The colour.
        colour: Option<ColourSpec>,
    },
    /// A carrier without a part.
    Unknown,
}

/// What a row of the cut list is for: the one piece, by its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CutFor {
    /// A rail or a duct, by its label and its surface ([`crate::text::carrier_on_page`]).
    Carrier(Id<Carrier>),
    /// A cable.
    Cable(Id<Device>),
    /// A wire, by its number; empty for a wire without one.
    Wire(String),
    /// A tube, which the list names as the tube markers do ([`crate::TubeRow::name_arg`]: the line tag, else the two
    /// ends).
    Tube(Box<crate::TubeRow>),
    /// The order row after the pieces of a tube part (else of a material, size and colour; doc 11 §8.2): the pieces
    /// with a length, those cut on site with them, their total and the order length, and the pieces without a length,
    /// which it does not count.
    Order(OrderLength),
}

/// What a tube part's order row counts (doc 11 §2.4 rule 6, §8.2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OrderLength {
    /// The tubes of its pieces, with a length or not, in their rows' order: the records the row stands for.
    pub tubes: Vec<AnyId>,
    /// The pieces with a length.
    pub pieces: u32,
    /// The pieces without a length.
    pub without_length: u32,
    /// The pieces cut on site, which no row of the list is: they are counted here, since they come from the same stock.
    pub on_site: u32,
    /// Their total in nanometres, each piece rounded as the list prints it.
    pub total: i128,
    /// The total rounded up to the part's order increment; the total where it names none.
    pub order: i128,
}

/// One row of the cut list: one piece, or the pieces of one length a duct is cut into.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CutRow {
    /// What it is cut from.
    pub what: CutWhat,
    /// What it is for.
    pub what_for: CutFor,
    /// The piece length in nanometres, rounded up to the cut increment (a wire's as the wire list prints it); `None`
    /// for a piece without a length.
    pub length: Option<i128>,
    /// How many pieces of that length: 1 but for a duct cut into several.
    pub pieces: u32,
    /// Which of its source's lengths it is, from 0: a duct cut into pieces of several lengths has a row for each.
    pub nth: u32,
    /// What the piece is cut for, by record: its carrier, its cable, its wire (its connection), its tube. A list's row
    /// names it, so that a click reaches it and a choice of rows keeps it.
    pub source: AnyId,
    /// Whether the length is not the one the piece is cut to, printed with "≈": a wire's along a way that no longer
    /// holds (doc 12 §8.5), a tube's estimate (doc 11 §2.4 rule 5).
    pub stale: bool,
    /// A wire without a length whose end is on a device without a location ([`crate::layout::unlocated_end`]): that
    /// device, which the list names as why the length is missing; `None` for every other piece.
    pub no_location: Option<Id<Device>>,
}

/// `cut_rows()`: the cut list's rows by group, in its order (see the module documentation).
pub fn cut_rows(q: &Q) -> Vec<(CutGroup, Vec<CutRow>)> {
    let (rails, ducts) = carrier_rows(q);
    vec![
        (CutGroup::Rails, rails),
        (CutGroup::Ducts, ducts),
        (CutGroup::Cables, cable_rows(q)),
        (CutGroup::Wires, wire_rows(q)),
        (CutGroup::Tubes, tube_rows(q)),
    ]
}

/// Carriers of one kind, part and piece length, in the order of their first carrier, each with how many such pieces it is
/// cut into and which of its lengths that is ([`CutRow::nth`]).
type CarrierGroup = (
    CarrierKind,
    Option<PartRef>,
    Option<i128>,
    Vec<(Id<Carrier>, u32, u32)>,
);

/// The rails' and the ducts' rows (with each duct's covers beside it).
fn carrier_rows(q: &Q) -> (Vec<CutRow>, Vec<CutRow>) {
    let table = q.table::<Carrier>();
    let mut surfaces: Vec<Id<MountingSurface>> =
        q.table::<MountingSurface>().iter().map(|(id, _)| id).collect();
    surfaces.sort();
    // Carriers grouped by kind, part and piece length, in the order of their first carrier.
    let mut groups: Vec<CarrierGroup> = Vec::new();
    for c in surfaces.into_iter().flat_map(|s| carriers_in_order(q, s)) {
        let Some(rec) = table.get(c) else { continue };
        if !matches!(rec.kind, CarrierKind::Rail | CarrierKind::Duct) {
            continue;
        }
        let mut cuts: Vec<(Option<i128>, u32)> = (carrier_cuts(q, c).into_iter())
            .map(|(l, n)| (Some(l), n))
            .collect();
        if cuts.is_empty() {
            cuts.push((None, 1));
        }
        for (nth, (length, pieces)) in (0..).zip(cuts) {
            match groups
                .iter_mut()
                .find(|g| g.0 == rec.kind && g.1 == rec.part && g.2 == length)
            {
                Some(g) => g.3.push((c, pieces, nth)),
                None => groups.push((rec.kind.clone(), rec.part.clone(), length, vec![(c, pieces, nth)])),
            }
        }
    }
    let (mut rails, mut ducts) = (Vec::new(), Vec::new());
    for (kind, part, length, carriers) in groups {
        let ids: Vec<_> = carriers.iter().map(|(c, ..)| *c).collect();
        let accessories = duct_accessories(q, &ids);
        for (c, pieces, nth) in carriers {
            let row = |what: CutWhat| CutRow {
                what,
                what_for: CutFor::Carrier(c),
                length,
                pieces,
                nth,
                source: c.cast(),
                stale: false,
                no_location: None,
            };
            if kind == CarrierKind::Rail {
                rails.push(row(part.clone().map_or(CutWhat::Unknown, CutWhat::Part)));
                continue;
            }
            ducts.push(row(part.clone().map_or(CutWhat::Unknown, CutWhat::Part)));
            for a in &accessories {
                ducts.push(row(CutWhat::Part(a.clone())));
            }
        }
    }
    (rails, ducts)
}

/// What the carriers `carriers` bring with them per unit (`carrier_accessories`, the choices of the first carrier's
/// enclosure device applied): a duct's cover, whatever a rail's part names.
pub(crate) fn carrier_brings(q: &Q, carriers: &[Id<Carrier>]) -> Vec<crate::DerivedAccessory> {
    let Some(device) = carriers.first().and_then(|c| {
        let surface = q.table::<Carrier>().get(*c)?.surface;
        let enclosure = q.table::<MountingSurface>().get(surface)?.enclosure;
        let device = q.table::<Enclosure>().get(enclosure)?.device;
        q.devices().get(device).cloned()
    }) else {
        return Vec::new();
    };
    crate::carrier_accessories(q, &device, carriers)
}

/// The parts the ducts `carriers` bring with them per unit ([`carrier_brings`]), each once.
pub(crate) fn duct_accessories(q: &Q, carriers: &[Id<Carrier>]) -> Vec<PartRef> {
    let mut out: Vec<PartRef> = Vec::new();
    for a in carrier_brings(q, carriers) {
        if !out.contains(&a.part) {
            out.push(a.part);
        }
    }
    out
}

/// A cable keyed by its tag: the tag's natural key, the cable, its part and its cut length.
type KeyedCable = (NaturalKey, Id<Device>, Option<PartRef>, Option<i128>);

/// The fitted cables' rows, in natural order of their tags.
fn cable_rows(q: &Q) -> Vec<CutRow> {
    let mut cables: Vec<KeyedCable> = q
        .devices()
        .iter()
        .filter(|(id, _)| crate::is_fitted(q, *id) && !crate::pre_assembled(q, *id))
        .filter_map(|(id, d)| {
            let length = match &d.aspects.cable.as_ref()?.length {
                LengthSource::Manual(n) => Some(cut_to(q, i128::from(n.0))),
                LengthSource::Missing => None,
                LengthSource::FromPart | LengthSource::Unknown(_) => return None,
            };
            let part = d.own_part().map(|u| u.part.clone());
            Some((natural_key(&short_tag(q, id)), id, part, length))
        })
        .collect();
    cables.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    cables
        .into_iter()
        .map(|(_, id, part, length)| CutRow {
            what: part.map_or(CutWhat::Unknown, CutWhat::Part),
            what_for: CutFor::Cable(id),
            length,
            pieces: 1,
            nth: 0,
            source: id.cast(),
            stale: false,
            no_location: None,
        })
        .collect()
}

/// The key a wire is cut by: its wire part, else its size and colour.
type WireKey = (Option<PartRef>, Option<Csa>, Option<ColourSpec>);

/// The wires' rows: by wire part (else size and colour) and length, in the order of size, colour, part number, then
/// length (no length last), the wires of one key and length in the numbering order.
fn wire_rows(q: &Q) -> Vec<CutRow> {
    let records = q.get::<WireRecordSet>(());
    let mut rows: Vec<(WireKey, CutRow)> = records
        .iter()
        .filter(|r| !r.flags.field && !matches!(r.length, WireLength::WithCable(_)))
        .map(|r| {
            let key: WireKey = match &r.wire_part {
                Some(p) => (Some(p.clone()), None, None),
                None => (
                    None,
                    r.csa.as_ref().map(|c| c.value.clone()),
                    r.colour.as_ref().map(|c| c.value.clone()),
                ),
            };
            let row = CutRow {
                what: match &key {
                    (Some(p), _, _) => CutWhat::Part(p.clone()),
                    (None, csa, colour) => CutWhat::Wire {
                        csa: csa.clone(),
                        colour: colour.clone(),
                    },
                },
                what_for: CutFor::Wire(r.number.clone().unwrap_or_default()),
                length: r.length.value().map(|n| i128::from(n.0)),
                pieces: 1,
                nth: 0,
                source: r.wire.id.cast(),
                stale: !r.length.exact(),
                no_location: r
                    .length
                    .value()
                    .is_none()
                    .then(|| crate::layout::unlocated_end(q, r))
                    .flatten(),
            };
            (key, row)
        })
        .collect();
    // A stable sort: the wires of one key and length keep the numbering order of the records.
    rows.sort_by_cached_key(|((part, csa, colour), row)| {
        (
            wire_order(q, part.as_ref(), csa.as_ref(), colour.as_ref()),
            row.length.is_none(),
            row.length,
        )
    });
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The order of a wire row of the cut list and the consumables (doc 13 §3.6, §9.3): its size in mm², its colour, then
/// its part number. A row of a wire part takes its size and colour from the part's wire section, so that it stands
/// among the rows of its size; a size in AWG or kcmil by its standard area ([`Csa::area_mm2`]); none sorts first.
pub(crate) type WireOrder = (Option<Dec3>, String, Option<NaturalKey>);

/// The [`WireOrder`] of a row of the wire part `part`, else of the size `csa` and the colour `colour`.
pub(crate) fn wire_order(
    q: &Q,
    part: Option<&PartRef>,
    csa: Option<&Csa>,
    colour: Option<&ColourSpec>,
) -> WireOrder {
    let Some(part) = part else {
        return (
            csa.and_then(Csa::area_mm2),
            colour.map(crate::colour_text).unwrap_or_default(),
            None,
        );
    };
    let section = crate::printed_part(q, part).and_then(|c| c.item.sections.wire.clone());
    (
        section.as_ref().map(|w| w.csa),
        section
            .as_ref()
            .and_then(|w| w.colour.as_ref())
            .map(crate::colour_text)
            .unwrap_or_default(),
        Some(natural_key(&printed_number(q, part))),
    )
}

/// The order of a tube row: the part number (else material, size and colour), then its length, none last.
type TubeOrder = (NaturalKey, NaturalKey, String, bool, Option<i128>);

/// A length rounded up to a step; the length itself without a step.
fn round_up(n: i128, step: Option<i128>) -> i128 {
    match step.filter(|s| *s > 0) {
        Some(s) if n > 0 => n.saturating_add(s - 1) / s * s,
        _ => n,
    }
}

/// The tubes' rows: by tube part (else material, size and colour) and length, in natural order of the part number
/// (else material, size, colour), then length (no length last), the tubes of one part and length in the tube rows'
/// order, each piece its cut length (the length and the allowance at both ends) rounded up, an estimate marked; after
/// the pieces of a part (else of a material, size and colour) its order row ([`CutFor::Order`]). A tube with an end in
/// another location is cut on site: it has no row, and its part's order row counts it.
fn tube_rows(q: &Q) -> Vec<CutRow> {
    let pieces = tube_pieces(q);
    let mut out = Vec::new();
    for group in pieces.chunk_by(|(_, a), (_, b)| a.what == b.what) {
        out.extend(group.iter().filter(|(site, _)| !site).map(|(_, r)| r.clone()));
        out.push(order_row(q, group));
    }
    out
}

/// The order row of the pieces `pieces` of one tube part (else of one material, size and colour): their count and
/// total, and the total rounded up to the part's `order_increment` (the total itself where it names none); marked as
/// an estimate where one of the pieces it counts is. Each piece with whether it is cut on site.
fn order_row(q: &Q, pieces: &[(bool, CutRow)]) -> CutRow {
    let on_site = pieces.iter().filter(|(site, _)| *site).count();
    let first = &pieces[0].1;
    let step = match &first.what {
        CutWhat::Part(p) => crate::printed_part(q, p)
            .and_then(|c| c.item.sections.fluid.as_ref()?.tube.as_ref()?.order_increment)
            .map(|n| i128::from(n.0)),
        _ => None,
    };
    let counted = || pieces.iter().map(|(_, r)| r).filter(|r| r.length.is_some());
    let total = counted()
        .filter_map(|r| r.length)
        .fold(0i128, i128::saturating_add);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    CutRow {
        what: first.what.clone(),
        what_for: CutFor::Order(OrderLength {
            tubes: pieces.iter().map(|(_, r)| r.source).collect(),
            pieces: count(counted().count()),
            without_length: count(pieces.len() - counted().count()),
            on_site: count(on_site),
            total,
            order: round_up(total, step),
        }),
        length: None,
        pieces: 1,
        nth: 0,
        source: first.source,
        stale: counted().any(|r| r.stale),
        no_location: None,
    }
}

/// The tubes' pieces, sorted (see [`tube_rows`]), each with whether it is cut on site.
fn tube_pieces(q: &Q) -> Vec<(bool, CutRow)> {
    let tubes = q.get::<TubeRows>(());
    let mut rows: Vec<(TubeOrder, (bool, CutRow))> = Vec::new();
    for t in tubes.iter() {
        let what = match &t.props.part {
            Some(p) => CutWhat::Part(PartRef::new(p.value)),
            None => CutWhat::Tube {
                material: t
                    .props
                    .material
                    .as_ref()
                    .map(|m| m.value.code().to_owned())
                    .unwrap_or_default(),
                size: t.props.size_text(),
                colour: t.props.colour.as_ref().map(|c| c.value.clone()),
            },
        };
        let length = t.cut_length.map(|n| cut_to(q, i128::from(n.0)));
        let key = match &what {
            CutWhat::Part(p) => (natural_key(&printed_number(q, p)), natural_key(""), String::new()),
            CutWhat::Tube {
                material,
                size,
                colour,
            } => (
                natural_key(material),
                natural_key(size),
                colour.as_ref().map(crate::colour_text).unwrap_or_default(),
            ),
            _ => (natural_key(""), natural_key(""), String::new()),
        };
        rows.push((
            (key.0, key.1, key.2, length.is_none(), length),
            (
                t.site,
                CutRow {
                    what,
                    what_for: CutFor::Tube(Box::new(t.clone())),
                    length,
                    pieces: 1,
                    nth: 0,
                    source: t.id.cast(),
                    stale: !t.length.exact(),
                    no_location: None,
                },
            ),
        ));
    }
    // A stable sort: the tubes of one part and length keep the tube rows' order.
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|(_, r)| r).collect()
}
