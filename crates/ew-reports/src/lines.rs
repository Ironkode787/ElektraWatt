// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lines a list prints on its pages (doc 09 §3.2, §3.8): its columns, the lines each row prints before any break,
//! and the heading lines above a page's rows. They are measured once for a state of the list ([`ListMeasureQ`]), in
//! the one measure of `ew_scene::table::MeasuredTable`, and the pagination and every page of the list (`ew-api`'s
//! list table) read that, so that a page draws the rows its pagination gave it, each on the lines it counted.

use std::ops::Range;
use std::sync::Arc;

use ew_derive::{Policy, Q, Query};
use ew_ids::Id;
use ew_mltext::{LangTag, MlText};
use ew_scene::forms::SheetMap;
use ew_scene::table::{MeasuredRowInput, MeasuredTable, TableColumn, TableRowKind};
use ew_schema::{ListArea, ReportBlock, ReportKind, ReportSource};

use crate::layout::Layouts;
use crate::paginate::carried_heading;
use crate::per_end::{EndColumn, EndLine};
use crate::printed::Printed;
use crate::rowset::{Row, RowKind, RowSet};

/// How a block's rows print on its pages: its columns and the lines of each row ([`PageForm::lines`]).
pub struct PageForm<'s> {
    /// The printed columns, their headings in the print language.
    pub columns: Vec<TableColumn>,
    printed: Vec<Printed<'s>>,
    per_end: Option<Vec<EndColumn>>,
}

/// One line a row prints before any break.
pub struct PrintedLine {
    /// A data line, or a heading across the row.
    pub kind: TableRowKind,
    /// One text per printed column (a heading its first).
    pub cells: Vec<String>,
    /// The column of the row set each printed column prints (`None` for the words of a line or an empty cell): where
    /// the row's links go on this line.
    pub sources: Vec<Option<usize>>,
}

impl<'s> PageForm<'s> {
    /// The form of `block`'s pages of the rows `set`, its headings in `lang`.
    pub fn of(block: &'s ReportBlock, set: &'s RowSet, lang: Option<&LangTag>) -> PageForm<'s> {
        let kind = match &block.source {
            ReportSource::Kind(k) => Some(k.clone()),
            _ => None,
        };
        let printed = crate::printed(block.columns.as_slice(), kind.as_ref(), set);
        let per_end = crate::per_end(block);
        let in_lang = |m: &MlText| ew_derive::text_in(m, lang).to_owned();
        let columns = match &per_end {
            Some(form) => form
                .iter()
                .map(|c| TableColumn {
                    header: in_lang(&c.heading),
                    weight: c.weight,
                })
                .collect(),
            None => printed
                .iter()
                .map(|&(_, weight, heading)| TableColumn {
                    header: in_lang(heading),
                    weight,
                })
                .collect(),
        };
        PageForm {
            columns,
            printed,
            per_end,
        }
    }

    /// Whether the page prints each end of a wire on a line of its own (doc 13 §3.1).
    pub fn is_per_end(&self) -> bool {
        self.per_end.is_some()
    }

    /// The lines `r` prints, its cells printed by `cell(r, column)`: a heading across the row, a data row on one line,
    /// or on two (the From end above the To end) where the page prints each end on a line of its own.
    pub fn lines(
        &self,
        r: &Row,
        cell: &dyn Fn(&Row, usize) -> String,
        lang: Option<&LangTag>,
    ) -> Vec<PrintedLine> {
        let printed_sources = || self.printed.iter().map(|&(i, _, _)| Some(i)).collect();
        match &self.per_end {
            Some(_) if r.kind != RowKind::Data => vec![PrintedLine {
                kind: TableRowKind::Heading,
                cells: vec![cell(r, 0)],
                sources: vec![None],
            }],
            Some(form) => (0..2)
                .map(|k| {
                    let (cells, sources) = form
                        .iter()
                        .map(|c| match &c.lines[k] {
                            EndLine::Cell(i) => (cell(r, *i), Some(*i)),
                            EndLine::Words(m) => (ew_derive::text_in(m, lang).to_owned(), None),
                            EndLine::Empty => (String::new(), None),
                        })
                        .unzip();
                    PrintedLine {
                        kind: TableRowKind::Data,
                        cells,
                        sources,
                    }
                })
                .collect(),
            None if r.kind == RowKind::Data => vec![PrintedLine {
                kind: TableRowKind::Data,
                cells: self.printed.iter().map(|&(i, _, _)| cell(r, i)).collect(),
                sources: printed_sources(),
            }],
            None => vec![PrintedLine {
                kind: TableRowKind::Heading,
                cells: vec![cell(r, 0)],
                sources: printed_sources(),
            }],
        }
    }
}

/// The column of `set` whose cell the pagination cannot know: the revision overview's Pages, the changed pages of a
/// revision, which read the page order the pagination runs inside (`ew_api`'s `revision_pages`). The pagination
/// measures it empty, and the page prints it on its row's first line, where it shrinks and is cut as any cell that
/// does not fit: it never takes a line the pagination did not count.
pub fn late_column(block: &ReportBlock, set: &RowSet) -> Option<usize> {
    matches!(block.source, ReportSource::Kind(ReportKind::RevisionOverview))
        .then(|| set.column("pages"))
        .flatten()
}

/// The measure of a list's pages: the lines its rows print ([`PageForm`]) and the heading lines its pages may print
/// above them (the block's head on its first page, a heading repeated as continued, [`carried_heading`]), measured
/// once in the one measure ([`MeasuredTable`]), with the frames of its pages. The pagination and every page of the
/// list read it ([`ListMeasureQ`]), so a page draws what its pagination counted.
#[derive(Debug, PartialEq, Eq)]
pub struct ListMeasure {
    /// The one measure; its leads are the head's lines, then each heading's text continued.
    pub table: MeasuredTable<'static>,
    /// The list area and the sheet map of each form of the chain (the last repeats).
    geometry: Vec<(ListArea, SheetMap)>,
    /// Each row's printed lines: the kind of each and the row-set column each of its cells prints (where its links go).
    pub lines: Vec<Vec<(TableRowKind, Vec<Option<usize>>)>>,
    /// Whether the page prints each end of a wire on a line of its own.
    pub per_end: bool,
    /// The leads of the first page.
    head: Vec<usize>,
    /// The lead that repeats the heading row at each index.
    continued: Vec<(usize, usize)>,
}

impl ListMeasure {
    /// The measure of `block`'s pages of the rows `set` on its form chain `layouts`, the cells printed by `cell`.
    pub fn of(
        q: &Q,
        block: &ReportBlock,
        set: &RowSet,
        layouts: &Layouts,
        cell: &dyn Fn(&Row, usize) -> String,
    ) -> ListMeasure {
        let lang = ew_derive::print_language(q);
        let (caption, legend) = (!block.caption.is_empty(), !block.legend.is_empty());
        let geometry: Vec<(ListArea, SheetMap)> = layouts
            .chain
            .iter()
            .map(|l| {
                let form = q.forms().get(l.form).or_else(|| {
                    ew_derive::starter_form(q, ew_schema::starter::NOGRID_FRAME)
                        .and_then(|id| q.forms().get(id))
                });
                match form {
                    Some(c) => {
                        let title_block = c.item.title_block.and_then(|t| q.forms().get(t));
                        (
                            c.item
                                .list_area(title_block.as_ref().map(|t| &t.item), caption, legend),
                            SheetMap::of(&c.item),
                        )
                    }
                    None => (ListArea::house(caption, legend), SheetMap::IDENTITY),
                }
            })
            .collect();
        let form = PageForm::of(block, set, lang.as_ref());
        let mut lines = Vec::with_capacity(set.rows.len());
        let mut rows = Vec::with_capacity(set.rows.len());
        for r in &set.rows {
            let printed = form.lines(r, cell, lang.as_ref());
            lines.push(printed.iter().map(|l| (l.kind, l.sources.clone())).collect());
            rows.push(MeasuredRowInput {
                sub_rows: printed.into_iter().map(|l| (l.kind, l.cells)).collect(),
                note: r.kind == RowKind::GroupFooter,
            });
        }
        let mut leads: Vec<String> = crate::page_head(q, block)
            .iter()
            .map(|t| ew_derive::text_in(&crate::words::in_languages(t), lang.as_ref()).to_owned())
            .collect();
        let head = (0..leads.len()).collect();
        let mut continued = Vec::new();
        for (i, r) in set.rows.iter().enumerate() {
            if r.kind == RowKind::Heading {
                continued.push((i, leads.len()));
                leads.push(crate::words::text(
                    &text!("list-heading-continued", cell(r, 0)),
                    lang.as_ref(),
                ));
            }
        }
        let per_end = form.is_per_end();
        let table = MeasuredTable::new(
            form.columns,
            rows,
            leads,
            geometry.first().map_or(SheetMap::IDENTITY, |g| g.1),
            crate::fonts(q),
            &crate::text_style_table(q),
        );
        ListMeasure {
            table,
            geometry,
            lines,
            per_end,
            head,
            continued,
        }
    }

    /// The heading lines a page that starts at row `start` of `set` prints above its rows, as leads of the table: the
    /// block's head above its first row, else the heading its first row stands under, continued; else none.
    pub fn leads(&self, set: &RowSet, start: u32) -> Vec<usize> {
        if start == 0 {
            return self.head.clone();
        }
        carried_heading(set, start)
            .and_then(|h| self.continued.iter().find(|(i, _)| *i == h).map(|(_, l)| *l))
            .into_iter()
            .collect()
    }

    /// The list-area rows the rows `rows` of `set` take on the `sub`-th page of a folio run, the heading lines above
    /// them included ([`crate::paginate::Measure`]).
    pub fn page_lines(&self, set: &RowSet, sub: usize, rows: Range<u32>) -> i64 {
        let Some((area, sheet)) = self.geometry.get(sub.min(self.geometry.len().saturating_sub(1))) else {
            return i64::from(rows.end.saturating_sub(rows.start));
        };
        let lead: i64 = self
            .leads(set, rows.start)
            .into_iter()
            .map(|l| self.table.lead_lines(l, area, *sheet))
            .sum();
        let at = |i: u32| usize::try_from(i).unwrap_or(usize::MAX);
        lead + self.table.lines(at(rows.start)..at(rows.end), area, *sheet)
    }
}

/// `list_measure(block)`: the measure of a list's pages ([`ListMeasure`]) of its rows (`report_rows`), measured once
/// for a state of what it reads; the pagination (`report_block_pages`) and every page of the list
/// (`ew_api`'s `page_table`) read it. Its cells print as the pagination prints them (a generated page's folio empty,
/// `crate::render::render_for_pagination`), but a table of contents', which is read on the page drawn only (its
/// pagination measures the rows of each round of the page order's count, `ReportEngine::toc_pages`), prints its folios
/// from the page order; the revision overview's Pages cell is measured empty ([`late_column`]).
#[derive(Debug)]
pub struct ListMeasureQ;

impl Query for ListMeasureQ {
    type Key = Id<ReportBlock>;
    type Value = ListMeasure;
    const FAMILY: &'static str = "list_measure";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<ReportBlock>) -> Arc<ListMeasure> {
        let Some(block) = q.report_blocks().get(*key) else {
            // No block, no list: an empty measure.
            return Arc::new(ListMeasure {
                table: MeasuredTable::new(
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    SheetMap::IDENTITY,
                    crate::fonts(q),
                    &crate::text_style_table(q),
                ),
                geometry: Vec::new(),
                lines: Vec::new(),
                per_end: false,
                head: Vec::new(),
                continued: Vec::new(),
            });
        };
        let rows = q.get::<crate::BlockRows>(*key);
        // Every page of a list prints its tags against one structure, its section's: the first page's stands for all.
        let opts = crate::render::RenderOptions {
            lang: ew_derive::print_language(q),
            page: Some(ew_derive::PageRef::Generated {
                block: *key,
                index: 0,
            }),
            ..Default::default()
        };
        let late = late_column(block, &rows);
        let toc = crate::paginate::is_toc(block);
        let cell = |r: &Row, i: usize| -> String {
            if late == Some(i) {
                return String::new();
            }
            r.cells
                .get(i)
                .map(|c| {
                    if toc {
                        crate::render::render(q, c, &opts)
                    } else {
                        crate::render::render_for_pagination(q, c, &opts)
                    }
                })
                .unwrap_or_default()
        };
        Arc::new(ListMeasure::of(
            q,
            block,
            &rows,
            &Layouts::of_block(q, block),
            &cell,
        ))
    }
}
