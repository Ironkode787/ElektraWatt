// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `toc`: the table of contents (FR-REP-003; folio 2 of the standard layout).

use ew_derive::{PageOrder, PageRef, Q, TocRow, TocRows};
use ew_ids::v5::report_page_id;
use ew_schema::{AnyId, ReportBlock, ReportKind};

use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, LinkRef, LinkTarget, NotDerived, Row, RowId, RowKey, RowSet};

/// The table of contents.
///
/// One row per page of the page order, in page order. Unlike every other kind it reads the page order (through
/// `TocRows`), so its rows are read only at draw and export time, never inside the pagination.
#[derive(Clone, Copy, Debug)]
pub struct Toc;

impl ReportKindDef for Toc {
    fn kind(&self) -> ReportKind {
        ReportKind::Toc
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Project
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            // The widths of the reference form (doc 09 §2.5): 63.42 | 135.17 | 62.37 mm; the function column
            // takes a part of the title's.
            ColumnDef::new("folio", CellType::Folio, text!("column-folio")).weighted(6_342),
            ColumnDef::new("title", CellType::Text, text!("column-title")).weighted(9_500),
            ColumnDef::new("function", CellType::Ident, text!("column-function-aspect")).weighted(4_017),
            ColumnDef::new("location", CellType::Ident, text!("column-location-aspect")).weighted(6_237),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        // Read inside the pagination (a row source or provider that reaches a TOC's rows from there), the
        // page order is still being computed: a cycle gives a not-derived set, never a panic.
        if let Err(cycle) = q.try_get::<PageOrder>(()) {
            return RowSet::not_derived(self.columns(), NotDerived::Cycle(cycle.family.to_owned()));
        }
        toc_set(&q.get::<TocRows>(()), |row| Cell::Folio(row.page))
    }
}

/// The table of contents of `rows`, one row per page, its folio cell `folio(row)`: the page's folio (`Cell::Folio`)
/// on the page drawn, its label while the page order's fixpoint measures the rows (the order that numbers the page is
/// not there yet: `ReportEngine::toc_pages`).
pub(crate) fn toc_set(rows: &[TocRow], folio: impl Fn(&TocRow) -> Cell) -> RowSet {
    let mut set = RowSet::new(Toc.columns());
    for row in rows {
        let (id, source): (RowId, AnyId) = match row.page {
            PageRef::Drawn(p) => (RowId::entity(p), p.cast()),
            PageRef::Divider(s) => (
                RowId(vec![
                    RowKey::Name("divider".to_owned()),
                    RowKey::Entity(s.as_uuid()),
                ]),
                s.cast(),
            ),
            PageRef::Generated { block, index } => (
                RowId(vec![RowKey::Entity(
                    report_page_id::<_, ()>(block, index).as_uuid(),
                )]),
                block.cast(),
            ),
        };
        let mut r = Row::data(
            id,
            vec![
                folio(row),
                Cell::Text(row.title.clone()),
                Cell::Ident(row.function.clone()),
                Cell::Ident(row.location.clone()),
            ],
        );
        r.links = vec![LinkRef::whole(0, LinkTarget::Page(row.page))];
        r.sources = vec![source];
        set.rows.push(r);
    }
    set
}
