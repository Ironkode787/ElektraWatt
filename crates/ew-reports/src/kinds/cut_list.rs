// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cut_list`: everything the fitter cuts to length (doc 13 §9.3, FR-MFG-030), from `ew_derive::cut_rows`; and
//! `tube_cut_list`, a block of a project made before the cut list, which prints the cut list's Tubes group.

use std::collections::BTreeMap;

use ew_derive::{CutFor, CutGroup, CutRow, CutWhat, OrderLength, Q, colour_text};
use ew_l10n::{List, Text, TextArg};
use ew_schema::{AnyId, ReportBlock, ReportKind};
use ew_units::Dec3;

use super::cable_overview::cable_end_cells;
use super::conn::{end_mltext, measured_cell, ml_cell, put, wire_type_cell, words_cell};
use super::fluid::end_cell;
use super::parts::part_number_cell;
use super::wire_list::{cut_on_site, ends_on_site, stale_note};
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, MissingReason, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::selecting;

/// The columns of the cut list: Part number, Description, For, From, To, Pieces, Length mm, Total m, Order m (a tube
/// part's order row's alone).
fn cut_columns() -> Vec<ColumnDef> {
    vec![
        ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(14),
        ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(30),
        ColumnDef::new("for", CellType::Text, text!("column-for")).weighted(30),
        ColumnDef::new("from", CellType::Text, text!("column-from")).weighted(14),
        ColumnDef::new("to", CellType::Text, text!("column-to")).weighted(14),
        ColumnDef::new("pieces", CellType::Number, text!("column-pieces")).weighted(6),
        ColumnDef::new("piece_length", CellType::Qty, text!("column-length-mm")).weighted(8),
        ColumnDef::new("total", CellType::Qty, text!("column-total-m")).weighted(8),
        ColumnDef::new("order", CellType::Qty, text!("column-order-m")).weighted(8),
    ]
}

/// The cut list: per group of `cut_rows` (Rails, Ducts, Cables, Wires, Tubes) a heading row and its rows, a group
/// without rows left out. A row is one piece: it prints the part's number and description (a wire without a part its
/// size and colour, a tube without one its material, size and colour), the piece it is for by its name, where a wire, a
/// cable or a tube runs from and to, one piece, the piece length in millimetres and the total in metres; a piece without
/// a length prints "length missing" and no total, a wire with an end on a device without a location why ("length missing: -102K2 has no location").
/// Row IDs: a heading `("cut", group)`, a row its record's (a duct's cover row the duct's with the cover's part).
#[derive(Clone, Copy, Debug)]
pub struct CutList;

impl ReportKindDef for CutList {
    fn kind(&self) -> ReportKind {
        ReportKind::CutList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Workshop
    }

    fn workshop(&self) -> bool {
        true
    }

    fn columns(&self) -> Vec<ColumnDef> {
        cut_columns()
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let groups = ew_derive::cut_rows(q);
        let mut columns = self.columns();
        // Order m belongs to tube order rows alone; leave it out where the project has none.
        let has_order = groups
            .iter()
            .any(|(_, rows)| rows.iter().any(|r| matches!(r.what_for, CutFor::Order(_))));
        if !has_order {
            columns.retain(|c| c.key != "order");
        }
        let mut set = RowSet::new(columns);
        let ends = piece_ends(q);
        let mut head = Vec::new();
        if let Some(what) = cut_on_site(q) {
            head.push(selecting(key!("list-cut-left-out")).with("what", what));
        }
        head.extend(ends_on_site(&ew_derive::consumable_rows(q)));
        head.extend(allowance_note(q, &groups));
        head.extend(estimate_note(&groups));
        let wires = groups.iter().filter(|(g, _)| *g == CutGroup::Wires);
        head.extend(stale_note(wires.flat_map(|(_, rows)| rows).any(|r| r.stale)));
        set.rows.extend(head_rows(q, set.columns.len(), &head));
        for (group, rows) in groups {
            if rows.is_empty() {
                continue;
            }
            let mut cells = vec![Cell::Empty; set.columns.len()];
            cells[0] = words_cell(&group_words(group));
            set.rows.push(Row {
                id: group_id(group),
                kind: RowKind::Heading,
                cells,
                links: Vec::new(),
                sources: Vec::new(),
            });
            for r in &rows {
                set.rows.push(cut_row(q, &set.columns, group, r, &ends));
            }
        }
        set
    }
}

/// The tube cut list of a project made before the cut list (doc 11 §8.2): the cut list's Tubes group, under the block's
/// own title. Report block… does not offer it: the cut list holds its rows.
#[derive(Clone, Copy, Debug)]
pub struct TubeCutList;

impl ReportKindDef for TubeCutList {
    fn kind(&self) -> ReportKind {
        ReportKind::TubeCutList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    /// The cut list's columns, each answering the key a block of the tube cut list of 0.3.5 stored for it
    /// (`ColumnDef::former`): the tube part's number, the material, size and colour in the description, the pieces,
    /// the total length.
    fn columns(&self) -> Vec<ColumnDef> {
        cut_columns()
            .into_iter()
            .map(|c| match c.key.as_str() {
                "part_number" => c.formerly(&["part"]),
                "description" => c.formerly(&["material", "size", "colour"]),
                "pieces" => c.formerly(&["count"]),
                "total" => c.formerly(&["length"]),
                _ => c,
            })
            .collect()
    }

    /// The Tubes group's rows, each one tube, with the identity a row had in the tube cut list of 0.3.5, its tube, and
    /// no source besides: a block's choice of rows made then names that tube alone.
    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let groups = ew_derive::cut_rows(q);
        let ends = piece_ends(q);
        let mut head = Vec::new();
        if q.get::<ew_derive::TubeRows>(()).iter().any(|t| t.site) {
            head.push(selecting(key!("list-cut-left-out")).with("what", "tubes"));
        }
        head.extend(allowance_note(q, &groups));
        head.extend(estimate_note(&groups));
        set.rows.extend(head_rows(q, set.columns.len(), &head));
        for (group, rows) in groups {
            if group == CutGroup::Tubes {
                for r in &rows {
                    let mut row = cut_row(q, &set.columns, group, r, &ends);
                    row.sources.clear();
                    set.rows.push(row);
                }
            }
        }
        set
    }

    fn offered(&self) -> bool {
        false
    }
}

/// The sentences at the head of a list, each a line across the table: what a reader needs to read it. Rows, so that
/// they go where the list goes, to its pages, its CSV and its XLSX.
pub(super) fn head_rows<'a>(q: &'a Q, columns: usize, notes: &'a [Text]) -> impl Iterator<Item = Row> + 'a {
    (0u32..).zip(notes).map(move |(i, note)| {
        let mut cells = vec![Cell::Empty; columns];
        if let Some(first) = cells.first_mut() {
            *first = ml_cell(crate::words::in_languages_sized(q, note));
        }
        Row {
            id: RowId(vec![RowKey::Name("head".to_owned()), RowKey::Index(i)]),
            kind: RowKind::GroupFooter,
            cells,
            links: Vec::new(),
            sources: Vec::new(),
        }
    })
}

/// What a tube's piece length holds beside its length, where a tube of the list has one and the project cuts with an
/// allowance: the tube list prints the length, this list the piece.
fn allowance_note(q: &Q, groups: &[(CutGroup, Vec<CutRow>)]) -> Option<Text> {
    let allowance = ew_derive::cut_allowance(q);
    let cut = groups
        .iter()
        .any(|(g, rows)| *g == CutGroup::Tubes && rows.iter().any(|r| r.length.is_some()));
    (cut && allowance.0 > 0).then(|| {
        let mm = ew_derive::mm_exact(i128::from(allowance.0));
        text!("list-cut-allowance", ew_l10n::TextArg::Measured(mm))
    })
}

/// What "≈" before a tube's length means, where the list has a tube whose length is the project's estimate.
fn estimate_note(groups: &[(CutGroup, Vec<CutRow>)]) -> Option<Text> {
    (groups.iter())
        .any(|(g, rows)| *g == CutGroup::Tubes && rows.iter().any(|r| r.stale))
        .then(|| text!("list-cut-estimate"))
}

/// A group's heading word.
fn group_words(group: CutGroup) -> Text {
    match group {
        CutGroup::Rails => text!("cell-group-rails"),
        CutGroup::Ducts => text!("cell-group-ducts"),
        CutGroup::Cables => text!("cell-group-cables"),
        CutGroup::Wires => text!("cell-group-wires"),
        CutGroup::Tubes => text!("cell-group-tubes"),
    }
}

/// The row ID of a group's heading.
fn group_id(group: CutGroup) -> RowId {
    RowId(vec![RowKey::Name("cut".to_owned()), RowKey::Index(group as u32)])
}

/// The From and To cells of every piece that runs from one place to another, by the record it is cut for: a wire's as
/// the wire list names its ends, a cable's as the cable list, a tube's as the tube list.
fn piece_ends(q: &Q) -> BTreeMap<AnyId, [Cell; 2]> {
    let wires = q.get::<ew_derive::WireRecordSet>(());
    let of_wire = |w: &ew_derive::WireRecord| {
        [0, 1].map(|i| {
            let names = Names::new(q);
            let text = end_mltext(q, &w.wire.ends[i], &names);
            names.cell(text)
        })
    };
    let mut out: BTreeMap<AnyId, [Cell; 2]> =
        (wires.iter()).map(|w| (w.wire.id.cast(), of_wire(w))).collect();
    out.extend(
        cable_end_cells(q, &wires)
            .into_iter()
            .map(|(id, ends)| (id.cast(), ends)),
    );
    out.extend(
        q.get::<ew_derive::TubeRows>(())
            .iter()
            .map(|t| (t.id.cast(), [&t.from, &t.to].map(|e| end_cell(q, e)))),
    );
    out
}

/// One row of the cut list: one piece, with its ends from `ends` ([`piece_ends`]).
fn cut_row(
    q: &Q,
    columns: &[ColumnDef],
    group: CutGroup,
    r: &CutRow,
    ends: &BTreeMap<AnyId, [Cell; 2]>,
) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    let mut set = |key: &str, cell: Cell| put(columns, &mut cells, key, cell);
    match &r.what {
        CutWhat::Part(p) => match ew_derive::printed_part(q, p) {
            Some(copy) => {
                set("part_number", part_number_cell(copy.item.part_number.as_str()));
                set("description", Cell::Text(copy.item.description.clone()));
            }
            None => set("part_number", Cell::Missing(MissingReason::Part)),
        },
        CutWhat::Wire { csa, colour } => set("description", wire_type_cell(q, csa.as_ref(), colour.as_ref())),
        CutWhat::Tube {
            material,
            size,
            colour,
        } => {
            let text = [
                material.clone(),
                size.clone(),
                colour.as_ref().map(colour_text).unwrap_or_default(),
            ]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
            set("description", measured_cell(q, &Text::bare(text)));
        }
        CutWhat::Unknown => set("part_number", Cell::Missing(MissingReason::Part)),
    }
    let what_for = match &r.what_for {
        CutFor::Carrier(c) => ew_derive::text::carrier_on_page(q, *c).map_or(Cell::Empty, |t| words_cell(&t)),
        CutFor::Cable(c) => Cell::Tag(*c),
        CutFor::Wire(number) => Cell::ident(number),
        CutFor::Tube(t) => Names::words(q, |name| Text::bare(t.name_arg(q, name))),
        CutFor::Order(order) => return order_row(columns, cells, r, order),
    };
    set("for", what_for);
    if let Some([from, to]) = ends.get(&r.source) {
        set("from", from.clone());
        set("to", to.clone());
    }
    set("pieces", Cell::Number(i64::from(r.pieces)));
    match r.length {
        Some(nm) => {
            set(
                "piece_length",
                Cell::stale_if(
                    Cell::Qty(Dec3(i64::try_from(nm / 1_000).unwrap_or(i64::MAX)), QtyUnit::None),
                    r.stale,
                ),
            );
            set(
                "total",
                Cell::stale_if(
                    Cell::Qty(
                        ew_derive::layout::metres_of_nm(nm.saturating_mul(i128::from(r.pieces))),
                        QtyUnit::None,
                    ),
                    r.stale,
                ),
            );
        }
        // Why, where a device at an end of the wire has no location (doc 13 §3.2).
        None => set(
            "piece_length",
            r.no_location.map_or(Cell::Missing(MissingReason::Length), |d| {
                Names::words(q, |name| text!("cell-length-missing-no-location", name(d, None)))
            }),
        ),
    }
    // The row is its record's (a duct's row and its cover's, of one duct, by their parts; of a duct cut into pieces of
    // several lengths, the rows after the first by which length they are).
    let mut id = match &r.what {
        CutWhat::Part(p) if group == CutGroup::Ducts => {
            RowId::entity(r.source).with(RowKey::Entity(p.copy.as_uuid()))
        }
        _ => RowId::entity(r.source),
    };
    if r.nth > 0 {
        id = id.with(RowKey::Index(r.nth));
    }
    let mut row = Row::data(id, cells);
    row.sources = vec![r.source];
    row
}

/// A tube part's order row (doc 11 §8.2), its part number and description already in `cells`: For "Order length" (with
/// the pieces cut on site, which it counts and no row lists, and the pieces without a length, which it does not count),
/// Pieces their count, Total m their total and Order m that total rounded up to the part's order increment, each after
/// "≈" where one of its pieces is an estimate. Its ID is its first piece's with "order"; it stands for the tubes of its
/// pieces.
fn order_row(columns: &[ColumnDef], mut cells: Vec<Cell>, r: &CutRow, order: &OrderLength) -> Row {
    let mut set = |key: &str, cell: Cell| put(columns, &mut cells, key, cell);
    let of = |key, n: u32| (n > 0).then(|| selecting(key).with("count", TextArg::Number(i64::from(n))));
    let what_for: Vec<TextArg> = std::iter::once(text!("cell-order-length"))
        .chain(of(key!("cell-order-on-site"), order.on_site))
        .chain(of(key!("cell-order-without-length"), order.without_length))
        .map(TextArg::from)
        .collect();
    let between = || Text::bare(" · ");
    set(
        "for",
        words_cell(&Text::bare(List::new(what_for, between(), between()))),
    );
    set("pieces", Cell::Number(i64::from(order.pieces)));
    if order.pieces > 0 {
        let metres = |nm| {
            Cell::stale_if(
                Cell::Qty(ew_derive::layout::metres_of_nm(nm), QtyUnit::None),
                r.stale,
            )
        };
        set("total", metres(order.total));
        set("order", metres(order.order));
    }
    let mut row = Row::data(
        RowId::entity(r.source).with(RowKey::Name("order".to_owned())),
        cells,
    );
    row.sources.clone_from(&order.tubes);
    row
}
