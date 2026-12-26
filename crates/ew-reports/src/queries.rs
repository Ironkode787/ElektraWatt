// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The query families of the report engine: a block's arranged rows and its generated pages.

use std::sync::Arc;

use ew_derive::{Cycle, GeneratedPage, Policy, Q, Query, ReportPagesProvider, folio_label, map_ml};
use ew_ids::Id;
use ew_schema::{Device, ManualSelection, ReportBlock, ReportKind, ReportSource};

use crate::arrange::{Arrangement, arrange};
use crate::kind::Registry;
use crate::layout::Layouts;
use crate::paginate::{BlockSpec, Continuation, Slice, is_toc, legend_first_sub, number, slice};
use crate::rowset::{Cell, CellType, NotDerived, Row, RowId, RowKey, RowSet};

/// `report_rows(block)`: the rows of a report block in final order, after the kind's row query, manual
/// selection, filter, sort and grouping (doc 09 §2.3, §3.3). Embedded blocks (PART DATA, cover tables)
/// read it as well as paginated ones; so will XLSX and CSV.
///
/// A missing block gives an empty set. A table of contents is not arranged: its row order is the page
/// order. A kind without a row query, a user SQL report (1.0) and a kind of a newer format give an empty
/// set marked [`NotDerived`].
///
/// Reading this for a table of contents reads `page_order`; never do so from inside the pagination.
#[derive(Debug)]
pub struct BlockRows;

impl Query for BlockRows {
    type Key = Id<ReportBlock>;
    type Value = RowSet;
    const FAMILY: &'static str = "report_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<ReportBlock>) -> Arc<RowSet> {
        let Some(block) = q.report_blocks().get(*key) else {
            return Arc::new(RowSet::new(Vec::new()));
        };
        let kind = match &block.source {
            ReportSource::Kind(k) => k,
            ReportSource::SqlQuery(_) => {
                return Arc::new(RowSet::not_derived(
                    Vec::new(),
                    NotDerived::Unsupported("sql_query".to_owned()),
                ));
            }
            ReportSource::Unknown(_) => {
                return Arc::new(RowSet::not_derived(
                    Vec::new(),
                    NotDerived::Unsupported("unknown source".to_owned()),
                ));
            }
        };
        let Some(def) = Registry::builtin().get(kind) else {
            let name = kind.name().unwrap_or("unknown kind");
            return Arc::new(RowSet::not_derived(
                Vec::new(),
                NotDerived::Unsupported(name.to_owned()),
            ));
        };
        let rows = def.rows(q, block);
        if is_toc(block) || !rows.is_derived() {
            return Arc::new(rows);
        }
        Arc::new(arranged(q, block, with_added_rows(q, rows, [&**block])))
    }
}

/// `rows` with the added rows of `blocks` after them (doc 09 §3.8), for a page and a file alike: each a data row of its
/// texts by column key (a column it does not name empty), keyed `n:added/i:<k>` by its place in the list, linking nowhere. A text in a column of
/// identifiers or addresses is one of them, a whole number in a column of numbers is that number, so that the block's
/// sorting places the row among the model's rows; every other text is a text cell.
pub fn with_added_rows<'b>(
    q: &Q,
    mut rows: RowSet,
    blocks: impl IntoIterator<Item = &'b ReportBlock>,
) -> RowSet {
    let added = blocks.into_iter().flat_map(|b| &b.added_rows);
    for (k, added) in added.enumerate() {
        let cells = rows
            .columns
            .iter()
            .map(|c| {
                let Some(text) = c.stored_text(q, &added.cells) else {
                    return Cell::Empty;
                };
                let plain = ew_derive::printed_text(q, &text).trim().to_owned();
                match c.ty {
                    CellType::Ident => Cell::Ident(plain),
                    CellType::Address => Cell::Address(plain),
                    CellType::Number => plain
                        .parse()
                        .map_or_else(|_| Cell::Text(text.clone()), Cell::Number),
                    _ => Cell::Text(text.clone()),
                }
            })
            .collect();
        let id = RowId(vec![
            RowKey::Name("added".to_owned()),
            RowKey::Index(u32::try_from(k).unwrap_or(u32::MAX)),
        ]);
        rows.rows.push(Row::data(id, cells));
    }
    rows
}

/// `rows` after the block's manual selection, filter, sort and grouping: the tail of [`BlockRows`], shared
/// with the exports that bring their own rows (`ew export bom --mode`).
pub fn arranged(q: &Q, block: &ReportBlock, rows: RowSet) -> RowSet {
    let how = Arrangement::of_block(block).with_heading(q, block);
    arrange(q, rows, &how)
}

/// `report_block_pages(block, toc_pages)`: the generated pages of a page-oriented block (doc 09 §3.2).
///
/// The key's `toc_pages` matters only for a table of contents (its page count is the `page_order`
/// fixpoint's); other blocks are asked with 0. An embedded block, and one without a first folio, has no
/// pages. Never reads `page_order`.
#[derive(Debug)]
pub struct BlockPages;

impl Query for BlockPages {
    type Key = (Id<ReportBlock>, u32);
    type Value = Vec<GeneratedPage>;
    const FAMILY: &'static str = "report_block_pages";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &(Id<ReportBlock>, u32)) -> Arc<Vec<GeneratedPage>> {
        let (id, toc_pages) = *key;
        let Some(block) = q.report_blocks().get(id) else {
            return Arc::new(Vec::new());
        };
        let Some(mut spec) = spec_of(q, id, block) else {
            return Arc::new(Vec::new());
        };
        spec.title = resolve_title(q, block, &spec.title);
        let layouts = Layouts::of_block(q, block);
        if is_toc(block) {
            // The page order settles the count and sets each page's rows (`ReportEngine::toc_pages`).
            let slices: Vec<Slice> = (0..toc_pages.max(1))
                .map(|k| Slice {
                    rows: 0..0,
                    group: None,
                    folio: 0,
                    sub: k,
                    note: None,
                    printed: true,
                })
                .collect();
            return Arc::new(number(&slices, &RowSet::new(Vec::new()), &spec, &layouts));
        }
        // A row source that reads the page order (or these pages) from inside the pagination is a cycle:
        // the block gets one placeholder page instead of a panic of the whole page order.
        let rows = match q.try_get::<BlockRows>(id) {
            Ok(rows) => rows,
            Err(cycle) => Arc::new(cycle_rows(&cycle)),
        };
        Arc::new(paginate_block(q, block, spec, &rows, &layouts))
    }
}

/// The pagination parameters of `block` ([`BlockSpec::of_block`]); a legend list (`layout_page`, doc 09 §3.2) takes
/// the folio number and section of the layout page it follows (`ew_derive::layout::block_folio`), its pages sub-pages
/// of it. A legend whose layout page is gone has none.
fn spec_of(q: &Q, id: Id<ReportBlock>, block: &ReportBlock) -> Option<BlockSpec> {
    let mut spec = BlockSpec::of_block(id, block)?;
    if block.layout_page.is_some() {
        let (first, section) = ew_derive::layout::block_folio(q, block);
        spec.first_folio = first?;
        spec.section = section;
        spec.continuation = Continuation::SubPage;
    }
    Some(spec)
}

/// The pages of `rows` by the one rule of every list ([`slice`]), measured as the pages draw them by the list's one
/// measure ([`crate::lines::ListMeasureQ`], read only where `rows` are the block's derived rows with data), a legend
/// list's pages numbered after its layout page at the first run of sub-pages no drawn page of its section holds
/// ([`legend_first_sub`]).
fn paginate_block(
    q: &Q,
    block: &ReportBlock,
    mut spec: BlockSpec,
    rows: &RowSet,
    layouts: &Layouts,
) -> Vec<GeneratedPage> {
    let slices = if profile_tables_fit_one_page(q, block, rows, layouts) {
        vec![Slice {
            rows: 0..u32::try_from(rows.rows.len()).unwrap_or(u32::MAX),
            group: None,
            folio: 0,
            sub: 0,
            note: None,
            printed: true,
        }]
    } else if rows.is_derived() && rows.data_rows() > 0 {
        let measure = q.get::<crate::lines::ListMeasureQ>(block.id);
        slice(rows, &spec, layouts, &|sub, range| {
            measure.page_lines(rows, sub, range)
        })
    } else {
        // A note: nothing is measured.
        slice(rows, &spec, layouts, &|_, range| {
            i64::from(range.end - range.start)
        })
    };
    if let Some(layout) = ew_derive::layout::legend_layout_page(q, block).and_then(|p| q.pages().get(p)) {
        let held: Vec<String> = q
            .pages()
            .iter()
            .filter(|(_, p)| p.folio.section == spec.section)
            .map(|(_, p)| folio_label(p))
            .collect();
        let count = u32::try_from(slices.len()).unwrap_or(u32::MAX);
        spec.first_sub = legend_first_sub(spec.first_folio, &folio_label(layout), &held, count);
    }
    number(&slices, rows, &spec, layouts)
}

/// Whether the `profile_tables` block `id`, on pages of its own, prints as one page in the cover's arrangement: the
/// one rule that the pagination ([`BlockPages`]) and the page's view (`ew-api`'s generated cover) both ask.
pub fn profile_tables_on_one_page(q: &Q, id: Id<ReportBlock>) -> bool {
    let Some(block) = q.report_blocks().get(id) else {
        return false;
    };
    let rows = q.get::<BlockRows>(id);
    profile_tables_fit_one_page(q, block, &rows, &Layouts::of_block(q, block))
}

/// Whether a page-oriented `profile_tables` block fits cleanly on one page as a compact cover-style layout.
fn profile_tables_fit_one_page(q: &Q, block: &ReportBlock, rows: &RowSet, layouts: &Layouts) -> bool {
    if block.embedded.is_some()
        || !matches!(block.source, ReportSource::Kind(ReportKind::ProfileTables))
        || !block.added_rows.is_empty()
        || !block.columns.is_empty()
        || !rows.is_derived()
        || rows.data_rows() == 0
    {
        return false;
    }
    let table_col = rows.column("table");
    let mut colour_rows = 0usize;
    let mut control_rows = 0usize;
    let mut mains_rows = 0usize;
    let mut has_colour_header = false;
    let mut has_colour_caption = false;
    let mut has_size_header = false;
    let mut has_note = false;
    for r in &rows.rows {
        let table = match table_col.and_then(|c| r.cells.get(c)) {
            Some(Cell::Ident(s)) => s.as_str(),
            _ => "",
        };
        match (table, r.kind) {
            ("colours", crate::rowset::RowKind::GroupHeader) => has_colour_header = true,
            ("colours", crate::rowset::RowKind::GroupFooter) => has_colour_caption = true,
            ("colours", crate::rowset::RowKind::Data) => colour_rows += 1,
            ("control", crate::rowset::RowKind::GroupHeader)
            | ("mains", crate::rowset::RowKind::GroupHeader) => has_size_header = true,
            ("control", crate::rowset::RowKind::Data) => control_rows += 1,
            ("mains", crate::rowset::RowKind::Data) => mains_rows += 1,
            ("note", crate::rowset::RowKind::GroupFooter) => has_note = true,
            _ => {}
        }
    }
    let has_colours = has_colour_header || colour_rows > 0;
    let size_rows = control_rows.max(mains_rows);
    let has_sizes = has_size_header || size_rows > 0;
    let units = ew_scene::embedded::cover_row_units(
        has_colours,
        has_colours,
        colour_rows,
        has_colour_caption,
        has_sizes,
        size_rows,
        has_note,
    );
    let (caption, legend) = (!block.caption.is_empty(), !block.legend.is_empty());
    let area = q.forms().get(layouts.first().form).map_or_else(
        || ew_schema::ListArea::house(caption, legend),
        |f| {
            let tb = f.item.title_block.and_then(|t| q.forms().get(t));
            f.item.list_area(tb.as_ref().map(|t| &t.item), caption, legend)
        },
    );
    let height = ew_units::Nm(area.row_top(area.rows).0 - area.top.0);
    ew_scene::embedded::cover_fits_height(units, height)
}

/// The page-title format with `{strip}`, `{device}` and `{layout}` resolved: the first device of the block's
/// manual selection (the first strip for `{strip}`) as the list names it ([`ew_derive::list_tag`]), so that renaming or renumbering the device renames the
/// pages ("Terminal Diagram {strip}"), and the folio of the layout page a legend list follows ("Legend of layout
/// {layout}"). A
/// placeholder without such a device or page stays as written.
fn resolve_title(q: &Q, block: &ReportBlock, title: &ew_mltext::MlText) -> ew_mltext::MlText {
    let devices: Vec<Id<Device>> = block
        .manual
        .include
        .as_slice()
        .iter()
        .map(|a| Id::<Device>::from_uuid(a.as_uuid()))
        .filter(|d| q.devices().contains(*d))
        .collect();
    let page = ew_derive::PageRef::Generated {
        block: block.id,
        index: 0,
    };
    let heading = ew_derive::list_display_structure(q, page);
    let tag = |d: Id<Device>| ew_derive::list_tag(q, d, None, &heading);
    let strip = devices
        .iter()
        .find(|d| q.devices().get(**d).is_some_and(|x| x.aspects.strip.is_some()))
        .map(|d| tag(*d));
    let device = devices.first().map(|d| tag(*d));
    let layout = ew_derive::layout::legend_layout_page(q, block)
        .and_then(|p| q.pages().get(p))
        .map(|p| folio_label(p));
    map_ml(title, |t| {
        let mut t = t.to_owned();
        if let Some(s) = &strip {
            t = t.replace("{strip}", s);
        }
        if let Some(d) = &device {
            t = t.replace("{device}", d);
        }
        if let Some(l) = &layout {
            t = t.replace("{layout}", l);
        }
        t
    })
}

/// The row ranges of the pages of the TOC block `block` when it lists `rows`: the rows of [`crate::kinds::Toc`] for them,
/// each folio printed by its label (the page order that numbers the pages is still settling), paged by the one rule of
/// every list ([`slice`], [`crate::lines::ListMeasure`]).
fn toc_pages(
    q: &Q,
    id: Id<ReportBlock>,
    block: &ReportBlock,
    rows: &[ew_derive::TocRow],
) -> Vec<std::ops::Range<u32>> {
    let Some(spec) = BlockSpec::of_block(id, block) else {
        return Vec::new();
    };
    let set = crate::kinds::toc_set(rows, |row| Cell::Ident(row.folio.clone()));
    let opts = crate::render::RenderOptions {
        lang: ew_derive::print_language(q),
        ..Default::default()
    };
    let cell = |r: &Row, i: usize| -> String {
        r.cells
            .get(i)
            .map(|c| crate::render::render_for_pagination(q, c, &opts))
            .unwrap_or_default()
    };
    let layouts = Layouts::of_block(q, block);
    let measure = crate::lines::ListMeasure::of(q, block, &set, &layouts, &cell);
    slice(&set, &spec, &layouts, &|sub, range| {
        measure.page_lines(&set, sub, range)
    })
    .into_iter()
    .map(|s| s.rows)
    .collect()
}

/// An empty, not-derived row set for a query cycle.
pub(crate) fn cycle_rows(cycle: &Cycle) -> RowSet {
    RowSet::not_derived(Vec::new(), NotDerived::Cycle(cycle.family.to_owned()))
}

/// The report engine: the [`ReportPagesProvider`] the session installs on every `Q`, so that
/// `page_order` includes the generated report pages.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReportEngine;

impl ReportPagesProvider for ReportEngine {
    fn pages(&self, q: &Q, block: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage> {
        let Some(b) = q.report_blocks().get(block) else {
            return Vec::new();
        };
        let key = (block, if is_toc(b) { toc_pages } else { 0 });
        match q.try_get::<BlockPages>(key) {
            Ok(pages) => (*pages).clone(),
            // The block's pages are already being computed: a row source reached the page order from
            // inside the pagination. One placeholder page keeps the folio, never a panic.
            Err(cycle) => match spec_of(q, block, b) {
                Some(spec) => paginate_block(q, b, spec, &cycle_rows(&cycle), &Layouts::of_block(q, b)),
                None => Vec::new(),
            },
        }
    }

    fn toc_pages(
        &self,
        q: &Q,
        block: Id<ReportBlock>,
        rows: &[ew_derive::TocRow],
    ) -> Vec<std::ops::Range<u32>> {
        match q.report_blocks().get(block) {
            Some(b) => toc_pages(q, block, b, rows),
            None => Vec::new(),
        }
    }
}

/// The report engine as a provider handle, for `Q::with_report_pages`.
pub fn engine() -> Arc<dyn ReportPagesProvider> {
    Arc::new(ReportEngine)
}

/// The arranged rows of a block (`q.get::<BlockRows>(block)`).
pub fn rows_of(q: &Q, block: Id<ReportBlock>) -> Arc<RowSet> {
    q.get::<BlockRows>(block)
}

/// The rows of the built-in report kind `kind` for the whole project: the rows a block of that kind
/// would list with no manual selection, no filter, no sort keys, no grouping and no page limits, in the kind's default
/// order; for `terminal_diagram` the rows of the strip `include`. The navigators read their tables from it, so a
/// printed list and its navigator never disagree.
///
/// `None` for an unknown kind, and for `terminal_diagram` without `include`. Not memoised (the navigator fetches it once
/// per revision for an open navigator only); it reads what the kind's row query reads and never `page_order`.
pub fn project_rows(q: &Q, kind: &ReportKind, include: Option<ew_ids::Uuid>) -> Option<RowSet> {
    let def = Registry::builtin().get(kind)?;
    let mut manual = ManualSelection::default();
    match include {
        Some(u) => {
            manual.include.insert(Id::from_uuid(u));
        }
        None if *kind == ReportKind::TerminalDiagram => return None,
        None => {}
    }
    let block = ReportBlock {
        id: Id::from_uuid(ew_ids::Uuid::nil()),
        v: 1,
        source: ReportSource::Kind(kind.clone()),
        manual,
        sort: Vec::new(),
        group: None,
        form: Id::from_uuid(ew_ids::Uuid::nil()),
        section: None,
        first_folio: None,
        continuation: Default::default(),
        title: Default::default(),
        empty: Default::default(),
        embedded: None,
        source_ref: None,
        extra: Default::default(),
        columns: Vec::new(),
        caption: Default::default(),
        legend: Default::default(),
        added_rows: Vec::new(),
        layout_page: None,
    };
    Some(def.rows(q, &block))
}
