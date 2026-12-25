// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `order_list`: every part of the job once, for the person who buys it (doc 13 §3.7, FR-REP-025). No second count: its
//! rows are the parts summary's component rows ([`super::PartsSummary`]) under a heading per kind of part, then the
//! consumables' rows under their headings Wire, Ferrules and lugs and Markers ([`super::Consumables`]), numbered through.

use ew_derive::{BomMode, BomRows, Q};
use ew_schema::{ReportBlock, ReportKind};
use ew_units::Dec3;

use super::conn::words_cell;
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, LinkRef, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};

/// The order list (see the module documentation). The parts come under a heading per kind of part, the kinds in the
/// order their first part comes in the parts summary; the Category column repeats a row's heading, so that a file of
/// the list sorts and filters by it: every file carries it, a page prints it only where it is chosen. Row IDs: the source row's ID under `order_list`, so a row keeps its identity when
/// rows are added; a heading `("order_list", "heading", n)`.
#[derive(Clone, Copy, Debug)]
pub struct OrderList;

impl ReportKindDef for OrderList {
    fn kind(&self) -> ReportKind {
        ReportKind::OrderList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("pos", CellType::Ident, text!("column-pos")).weighted(4),
            ColumnDef::new("qty", CellType::Qty, text!("column-qty")).weighted(5),
            ColumnDef::new("unit", CellType::Ident, text!("column-unit")).weighted(4),
            ColumnDef::new("order_number", CellType::Ident, text!("column-order-number"))
                .weighted(12)
                .of_part("order_number"),
            ColumnDef::new("manufacturer", CellType::Ident, text!("column-manufacturer")).weighted(11),
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(15),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(28),
            ColumnDef::new("counted", CellType::Text, text!("column-counted")).weighted(26),
            ColumnDef::new("category", CellType::Text, text!("column-category")).weighted(10),
            ColumnDef::new("type", CellType::Ident, text!("column-type"))
                .weighted(14)
                .of_part("type_designation"),
            ColumnDef::new("gtin", CellType::Ident, text!("column-gtin"))
                .weighted(13)
                .of_part("gtin"),
            ColumnDef::new("tags", CellType::Range, text!("column-tags")).weighted(19),
            ColumnDef::new("folios", CellType::Folios, text!("column-folios")).weighted(8),
        ]
    }

    /// Pos to Counted from; the category, Type, GTIN, Tags and Folios are offered.
    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "pos",
            "qty",
            "unit",
            "order_number",
            "manufacturer",
            "part_number",
            "description",
            "counted",
        ])
    }

    /// The category: the page shows it as the headings.
    fn filed(&self) -> &'static [&'static str] {
        &["category"]
    }

    fn rows(&self, q: &Q, block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let mut set = RowSet::new(columns.clone());
        let mut pos = 0u32;
        let mut headings = 0u32;
        // The parts summary's component rows, grouped by the kind of their part, the kinds in the order their first part
        // comes; the rows keep their order inside a kind.
        let summary = super::PartsSummary.rows_in_mode(q, BomMode::Component);
        let bom = q.get::<BomRows>(BomMode::Component);
        let parts = q.parts();
        let mut groups: Vec<(ew_schema::PartKind, Vec<&Row>)> = Vec::new();
        for (row, b) in summary.rows.iter().zip(bom.iter()) {
            let kind = parts
                .get(b.key.part)
                .map(|c| c.item.kind.clone())
                .unwrap_or_default();
            match groups.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((kind, vec![row])),
            }
        }
        for (kind, rows) in &groups {
            let heading = ew_derive::text::part_kind_plural(kind);
            push_heading(&mut set, &mut headings, &heading);
            for row in rows {
                pos += 1;
                set.rows.push(taken(&columns, &summary, row, pos, &heading));
            }
        }
        // The consumables under their own headings.
        let consumables = super::Consumables.rows(q, block);
        let mut heading = None;
        let mut notes = 0;
        for row in &consumables.rows {
            match row.kind {
                // What the consumables say at their head, the order list says at its own.
                RowKind::GroupFooter => {
                    let mut cells = vec![Cell::Empty; columns.len()];
                    cells[0] = row.cells.first().cloned().unwrap_or(Cell::Empty);
                    set.rows.insert(
                        notes,
                        Row {
                            id: row.id.clone(),
                            kind: RowKind::GroupFooter,
                            cells,
                            links: Vec::new(),
                            sources: Vec::new(),
                        },
                    );
                    notes += 1;
                }
                RowKind::Heading => {
                    let words = row.cells.first().cloned().unwrap_or(Cell::Empty);
                    headings += 1;
                    let mut cells = vec![Cell::Empty; columns.len()];
                    cells[0] = words.clone();
                    set.rows.push(Row {
                        id: RowId(vec![
                            RowKey::Name("order_list".to_owned()),
                            RowKey::Name("heading".to_owned()),
                            RowKey::Index(headings),
                        ]),
                        kind: RowKind::Heading,
                        cells,
                        links: Vec::new(),
                        sources: Vec::new(),
                    });
                    heading = Some(words);
                }
                _ => {
                    pos += 1;
                    let mut r = taken_cells(&columns, &consumables, row, pos);
                    if let Some(at) = columns.iter().position(|c| c.key == "category") {
                        r.cells[at] = heading.clone().unwrap_or(Cell::Empty);
                    }
                    set.rows.push(r);
                }
            }
        }
        set
    }
}

/// A heading row of the parts of one kind.
fn push_heading(set: &mut RowSet, n: &mut u32, words: &ew_l10n::Text) {
    *n += 1;
    let mut cells = vec![Cell::Empty; set.columns.len()];
    cells[0] = words_cell(words);
    set.rows.push(Row {
        id: RowId(vec![
            RowKey::Name("order_list".to_owned()),
            RowKey::Name("heading".to_owned()),
            RowKey::Index(*n),
        ]),
        kind: RowKind::Heading,
        cells,
        links: Vec::new(),
        sources: Vec::new(),
    });
}

/// The parts summary's row `row` of `from` as an order list's row numbered `pos`, under `heading`.
fn taken(columns: &[ColumnDef], from: &RowSet, row: &Row, pos: u32, heading: &ew_l10n::Text) -> Row {
    let mut r = taken_cells(columns, from, row, pos);
    if let Some(at) = columns.iter().position(|c| c.key == "category") {
        r.cells[at] = words_cell(heading);
    }
    r
}

/// The row `row` of the list `from` in the order list's columns, by key, numbered `pos`, its links in the columns
/// that print their cells; a count is a quantity, as the column's type is.
fn taken_cells(columns: &[ColumnDef], from: &RowSet, row: &Row, pos: u32) -> Row {
    let cell_of = |key: &str| {
        from.column(key)
            .and_then(|i| row.cells.get(i).cloned())
            .unwrap_or(Cell::Empty)
    };
    let cells = columns
        .iter()
        .map(|c| match c.key.as_str() {
            "pos" => Cell::Ident(pos.to_string()),
            "qty" => match from.column("qty").or_else(|| from.column("quantity")) {
                Some(i) => match row.cells.get(i).cloned().unwrap_or(Cell::Empty) {
                    Cell::Number(n) => Cell::Qty(Dec3::from_int(n).unwrap_or(Dec3(i64::MAX)), QtyUnit::None),
                    other => other,
                },
                None => Cell::Empty,
            },
            key => cell_of(key),
        })
        .collect();
    let links = row
        .links
        .iter()
        .filter_map(|l| {
            let key = &from.columns.get(usize::from(l.column))?.key;
            let column = columns.iter().position(|c| c.key == *key)?;
            Some(LinkRef {
                column: u16::try_from(column).ok()?,
                ..*l
            })
        })
        .collect();
    let mut keys = vec![RowKey::Name("order_list".to_owned())];
    keys.extend(row.id.0.iter().cloned());
    Row {
        id: RowId(keys),
        kind: RowKind::Data,
        cells,
        links,
        sources: row.sources.clone(),
    }
}
