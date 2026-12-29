// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `consumables`: what to order of what the wires consume, beside the parts list (doc 13 §3.6, FR-MFG-049), from
//! `ew_derive::consumable_rows`.

use ew_derive::{EndForm, Q, csa_with_unit};
use ew_l10n::{List, Text, TextArg};
use ew_schema::{OrderUnit, PartRef, ReportBlock, ReportKind};

use super::conn::{measured_cell, put, wire_type_cell, words_cell};
use super::cut_list::head_rows;
use super::parts::{part_number_cell, qty_cell, unit_cell};
use super::wire_list::{cut_on_site, ends_on_site, stale_note};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::selecting;

/// The consumables: three groups, each under a heading row, a group without rows left out.
///
/// - Wire: per wire part (else size and colour) the wires (For) and their summed lengths in metres exact to the
///   millimetre; with wires without a length "0.45 and 7 wires without a length", with none "length missing for 7
///   wires"; the metres after "≈" when a length of the sum is not exact (`WireLength::exact`), beside wires without a
///   length too.
/// - Ferrules and lugs: per part the ends it is crimped on (a twin ferrule once), For the wires' sizes ("2 × 0.75 mm²"
///   for a twin ferrule); ends the stock has no part for under their size, "no ferrule found".
/// - Markers: per marker part the labels it prints, For the set ("Wire markers"), or each set with its labels where the
///   part marks several ("Wire markers 82, Tube markers 14"); per label set without a part its labels.
///
/// Row IDs: a heading `("consumables", group)`, a row `("consumables", group, n)`.
#[derive(Clone, Copy, Debug)]
pub struct Consumables;

impl ReportKindDef for Consumables {
    fn kind(&self) -> ReportKind {
        ReportKind::Consumables
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Workshop
    }

    fn workshop(&self) -> bool {
        true
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(14),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(34),
            ColumnDef::new("for", CellType::Text, text!("column-for")).weighted(16),
            ColumnDef::new("quantity", CellType::Qty, text!("column-quantity")).weighted(16),
            ColumnDef::new("unit", CellType::Ident, text!("column-unit")).weighted(5),
            ColumnDef::new("manufacturer", CellType::Ident, text!("column-manufacturer")).weighted(15),
            ColumnDef::new("order_number", CellType::Ident, text!("column-order-number"))
                .weighted(15)
                .of_part("order_number"),
            ColumnDef::new("counted", CellType::Text, text!("column-counted")).weighted(25),
        ]
    }

    /// The columns it prints of its own; Manufacturer, Order number and Counted from are offered (doc 13 §3.7).
    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&["part_number", "description", "for", "quantity", "unit"])
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let c = ew_derive::consumable_rows(q);
        let mut groups: Vec<(Text, Vec<Vec<Cell>>)> = Vec::new();
        let wires = c
            .wires
            .iter()
            .map(|w| {
                let (number, description) = match &w.part {
                    Some(p) => part_cells(q, p),
                    None => (Cell::Empty, wire_type_cell(q, w.csa.as_ref(), w.colour.as_ref())),
                };

                let count = |n: usize| TextArg::Number(i64::try_from(n).unwrap_or(i64::MAX));
                let more = order_part(
                    q,
                    w.part.as_ref(),
                    selecting(key!("cell-counted-wires")).with("count", count(w.wires)),
                );
                let metres = ew_derive::layout::metres_of_nm(w.length);
                let quantity = match (w.without_length, w.wires) {
                    (0, _) => Cell::stale_if(qty_cell(metres), w.stale),
                    (missing, all) if missing == all => {
                        words_cell(&selecting(key!("cell-length-missing-for")).with("count", count(missing)))
                    }
                    // The metres of the wires with a length, after "≈" when one of them is not exact, and beside them
                    // the wires without one.
                    (missing, _) => Cell::stale_if(
                        measured_cell(
                            q,
                            &selecting(key!("cell-metres-and-missing"))
                                .with("metres", metres.to_string())
                                .with("count", count(missing)),
                        ),
                        w.stale,
                    ),
                };
                cells(
                    &columns,
                    number,
                    description,
                    words_cell(&selecting(key!("cell-wires-count")).with("count", count(w.wires))),
                    quantity,
                    OrderUnit::Metre,
                    more,
                )
            })
            .collect();
        groups.push((text!("cell-group-wire"), wires));
        let ends = c
            .ends
            .iter()
            .map(|e| {
                let sizes: Vec<TextArg> = e
                    .sizes
                    .iter()
                    .filter_map(csa_with_unit)
                    .map(|s| match e.form {
                        EndForm::TwinFerrule => TextArg::Text(text!("cell-twin-size", s)),
                        EndForm::Ferrule | EndForm::RingLug => TextArg::Plain(s),
                    })
                    .collect();
                let what_for = measured_cell(
                    q,
                    &Text::bare(List::new(
                        sizes,
                        text!("cell-list-comma"),
                        text!("cell-list-comma"),
                    )),
                );
                let (number, description) = match e.part {
                    Some(p) => part_cells(q, &PartRef::new(p)),
                    None => (
                        Cell::Empty,
                        words_cell(&match e.form {
                            EndForm::Ferrule | EndForm::TwinFerrule if e.sizes.is_empty() => {
                                text!("cell-no-ferrule-no-csa")
                            }
                            EndForm::Ferrule => text!("cell-no-ferrule"),
                            EndForm::TwinFerrule => text!("cell-no-twin-ferrule"),
                            EndForm::RingLug => text!("cell-no-ring-lug"),
                        }),
                    ),
                };
                let count = i64::try_from(e.count).unwrap_or(i64::MAX);
                let ends = match e.form {
                    EndForm::TwinFerrule => key!("cell-counted-twin-ends"),
                    EndForm::RingLug => key!("cell-counted-stud-ends"),
                    EndForm::Ferrule => key!("cell-counted-ends"),
                };
                let more = order_part(
                    q,
                    e.part.map(PartRef::new).as_ref(),
                    selecting(ends).with("count", TextArg::Number(count)),
                );
                cells(
                    &columns,
                    number,
                    description,
                    what_for,
                    Cell::Number(count),
                    OrderUnit::Piece,
                    more,
                )
            })
            .collect();
        groups.push((text!("cell-group-ferrules"), ends));
        // A marker part once, with its total; where it marks several label sets, For names each with its labels. A set
        // without a part is a row of its own: each is chosen in the label program.
        let mut uses: Vec<Vec<&ew_derive::MarkerUse>> = Vec::new();
        for m in &c.markers {
            match uses
                .iter_mut()
                .find(|u| m.part.is_some() && u.first().is_some_and(|f| f.part == m.part))
            {
                Some(u) => u.push(m),
                None => uses.push(vec![m]),
            }
        }
        let markers = uses
            .iter()
            .map(|u| {
                let first = u[0];
                let (number, description) = match first.part {
                    Some(p) => part_cells(q, &PartRef::new(p)),
                    None => (Cell::Empty, words_cell(&text!("cell-no-marker"))),
                };
                let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
                let what_for = match u.as_slice() {
                    [one] => ew_derive::text::label_set(one.set),
                    several => Text::bare(List::new(
                        several
                            .iter()
                            .map(|m| {
                                TextArg::Text(text!(
                                    "cell-set-labels",
                                    ew_derive::text::label_set(m.set),
                                    TextArg::Number(count(m.labels))
                                ))
                            })
                            .collect(),
                        text!("cell-list-comma"),
                        text!("cell-list-comma"),
                    )),
                };
                // The labels by their set: "Wire markers 90, Tube markers 22".
                let by_set = Text::bare(List::new(
                    u.iter()
                        .map(|m| {
                            TextArg::Text(text!(
                                "cell-set-labels",
                                ew_derive::text::label_set(m.set),
                                TextArg::Number(count(m.labels))
                            ))
                        })
                        .collect(),
                    text!("cell-list-comma"),
                    text!("cell-list-comma"),
                ));
                let more = order_part(q, first.part.map(PartRef::new).as_ref(), by_set);
                cells(
                    &columns,
                    number,
                    description,
                    words_cell(&what_for),
                    Cell::Number(count(u.iter().map(|m| m.labels).sum())),
                    OrderUnit::Piece,
                    more,
                )
            })
            .collect();
        groups.push((text!("cell-group-markers"), markers));
        let mut set = RowSet::new(columns);
        // Wires laid on site do not count their lengths, and no end outside the cabinet, a cable core's too, its ferrule
        // or lug; without a cabinet that says which end is outside it, each end counts. A wire's markers count for every
        // end; a core has none.
        let drawn = q.table::<ew_schema::LayoutSpace>().iter().next().is_some();
        let lengths = matches!(cut_on_site(q), Some("wires" | "both")).then(|| {
            if drawn {
                text!("list-consumables-left-out")
            } else {
                text!("list-consumables-lengths-left-out")
            }
        });
        let left_out: Vec<TextArg> = (lengths.into_iter().chain(ends_on_site(&c)))
            .map(TextArg::Text)
            .collect();
        let mut head = Vec::new();
        if !left_out.is_empty() {
            let between = || Text::bare(" ");
            head.push(Text::bare(List::new(left_out, between(), between())));
        }
        head.extend(stale_note(c.wires.iter().any(|w| w.stale)));
        set.rows.extend(head_rows(q, set.columns.len(), &head));
        for (g, (words, rows)) in groups.into_iter().enumerate() {
            if rows.is_empty() {
                continue;
            }
            let g = u32::try_from(g).unwrap_or(u32::MAX);
            let id = |more: Option<u32>| {
                let mut keys = vec![RowKey::Name("consumables".to_owned()), RowKey::Index(g)];
                keys.extend(more.map(RowKey::Index));
                RowId(keys)
            };
            let mut heading = vec![Cell::Empty; set.columns.len()];
            heading[0] = words_cell(&words);
            set.rows.push(Row {
                id: id(None),
                kind: RowKind::Heading,
                cells: heading,
                links: Vec::new(),
                sources: Vec::new(),
            });
            for (n, cells) in rows.into_iter().enumerate() {
                set.rows
                    .push(Row::data(id(Some(u32::try_from(n).unwrap_or(u32::MAX))), cells));
            }
        }
        set
    }
}

/// The part-number and description cells of a part use, as it prints ([`ew_derive::printed_part`]).
fn part_cells(q: &Q, part: &PartRef) -> (Cell, Cell) {
    ew_derive::printed_part(q, part).map_or((Cell::Empty, Cell::Empty), |c| {
        (
            part_number_cell(c.item.part_number.as_str()),
            Cell::Text(c.item.description.clone()),
        )
    })
}

/// The offered cells of a row of `part`: its manufacturer, its order number and what its quantity is counted from.
struct More {
    manufacturer: Cell,
    order_number: Cell,
    counted: Cell,
}

/// The offered cells of a consumables row of `part` (`None`: a row without a part), counted from `counted`.
fn order_part(q: &Q, part: Option<&PartRef>, counted: Text) -> More {
    let printed = part.and_then(|p| ew_derive::printed_part(q, p));
    let [order_number, _, _] = super::parts::order_cells(printed.as_ref().map(|c| &c.item));
    More {
        manufacturer: printed.map_or(Cell::Empty, |c| {
            super::parts::part_maker_cell(q, &c.item.manufacturer, c.item.part_number.as_str())
        }),
        order_number,
        counted: measured_cell(q, &counted),
    }
}

/// A row's cells in the columns' order.
fn cells(
    columns: &[ColumnDef],
    number: Cell,
    description: Cell,
    what_for: Cell,
    qty: Cell,
    unit: OrderUnit,
    more: More,
) -> Vec<Cell> {
    let mut cells = vec![Cell::Empty; columns.len()];
    put(columns, &mut cells, "part_number", number);
    put(columns, &mut cells, "description", description);
    put(columns, &mut cells, "for", what_for);
    put(columns, &mut cells, "quantity", qty);
    put(columns, &mut cells, "unit", unit_cell(&unit));
    put(columns, &mut cells, "manufacturer", more.manufacturer);
    put(columns, &mut cells, "order_number", more.order_number);
    put(columns, &mut cells, "counted", more.counted);
    cells
}
