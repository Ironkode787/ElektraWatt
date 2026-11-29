// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lines a list prints on its pages (doc 09 §3.2, §3.8): its columns, the lines each row prints before any break,
//! and the heading lines above a page's rows. The pagination measures these lines ([`measure`]) and a page draws them
//! (`ew-api`'s list table), both through the one measure of `ew_scene::table::MeasuredTable`, so that a page draws
//! the rows its pagination gave it, each on the lines it counted.

use std::ops::Range;

use ew_derive::Q;
use ew_mltext::{LangTag, MlText};
use ew_scene::forms::SheetMap;
use ew_scene::table::{MeasuredRowInput, MeasuredTable, TableColumn, TableRowKind};
use ew_schema::{ListArea, ReportBlock, ReportKind, ReportSource};

use crate::layout::Layouts;
use crate::paginate::{Measure, carried_heading};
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

/// The heading lines a page of `block` prints above its rows when it starts at row `start` of `set`: the block's head
/// above its first row ([`crate::page_head`]), else the heading its first row stands under, said as continued
/// ([`carried_heading`]), printed by `cell` as the heading is; else none.
pub fn lead_lines(
    q: &Q,
    block: &ReportBlock,
    set: &RowSet,
    start: u32,
    cell: &dyn Fn(&Row, usize) -> String,
    lang: Option<&LangTag>,
) -> Vec<String> {
    if start == 0 {
        return crate::page_head(q, block)
            .iter()
            .map(|t| ew_derive::text_in(&crate::words::in_languages(t), lang).to_owned())
            .collect();
    }
    carried_heading(set, start)
        .map(|h| crate::words::text(&text!("list-heading-continued", cell(&set.rows[h], 0)), lang))
        .into_iter()
        .collect()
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

/// The measure of `block`'s pages of the rows `set` on its form chain `layouts` ([`Measure`]): the lines its rows
/// print ([`PageForm`], their cells printed by `cell`) and the heading lines above them ([`lead_lines`]), as the page
/// breaks them when it is drawn.
pub(crate) fn measure<'a>(
    q: &'a Q,
    block: &'a ReportBlock,
    set: &'a RowSet,
    layouts: &Layouts,
    cell: &'a dyn Fn(&Row, usize) -> String,
) -> Box<Measure<'a>> {
    let lang = ew_derive::print_language(q);
    let (caption, legend) = (!block.caption.is_empty(), !block.legend.is_empty());
    let geometry: Vec<(ListArea, SheetMap)> = layouts
        .chain
        .iter()
        .map(|l| match q.forms().get(l.form) {
            Some(c) => {
                let title_block = c.item.title_block.and_then(|t| q.forms().get(t));
                (
                    c.item
                        .list_area(title_block.as_ref().map(|t| &t.item), caption, legend),
                    SheetMap::of(&c.item),
                )
            }
            None => (ListArea::house(caption, legend), SheetMap::IDENTITY),
        })
        .collect();
    let form = PageForm::of(block, set, lang.as_ref());
    let rows = set
        .rows
        .iter()
        .map(|r| MeasuredRowInput {
            sub_rows: form
                .lines(r, cell, lang.as_ref())
                .into_iter()
                .map(|l| (l.kind, l.cells))
                .collect(),
        })
        .collect();
    let table = MeasuredTable::new(
        form.columns,
        rows,
        geometry[0].1,
        crate::fonts(q),
        &crate::text_style_table(q),
    );
    Box::new(move |sub: usize, range: Range<u32>| {
        let (area, sheet) = &geometry[sub.min(geometry.len() - 1)];
        let lead: i64 = lead_lines(q, block, set, range.start, cell, lang.as_ref())
            .iter()
            .map(|t| table.heading_lines(t, area, *sheet))
            .sum();
        let at = |i: u32| usize::try_from(i).unwrap_or(usize::MAX);
        lead + table.lines(at(range.start)..at(range.end), area, *sheet)
    })
}
