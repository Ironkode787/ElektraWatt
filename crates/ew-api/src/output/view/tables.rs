// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tables of a page's view (see the module documentation of `view`): the report table of a generated page and
//! the embedded report blocks of a drawn one, the cover's tables, a row's links.

#[allow(clippy::wildcard_imports)]
use super::*;

/// `page_table(page)`: the printed table of a generated page; `None` for other pages. Its own memo: it reads
/// `page_order` and the block's rows, so a page-order or row change that keeps this page's printed table is cut
/// off here and does not rebuild its tables layer.
#[derive(Debug)]
pub struct PageTableOf;

impl Query for PageTableOf {
    type Key = PageRef;
    type Value = Option<TableView>;
    const FAMILY: &'static str = "page_table";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PageRef) -> Arc<Option<TableView>> {
        // A drawn page or a divider has no table.
        if !matches!(key, PageRef::Generated { .. }) {
            read_record(q, *key);
            return Arc::new(None);
        }
        let order = q.get::<PageOrder>(());
        Arc::new(order.generated(*key).and_then(|g| {
            if q.get::<GeneratedCoverOf>(*key).is_some() {
                return None;
            }
            Some(table_view(q, g, *key))
        }))
    }
}

/// `generated_cover(page)`: the cover's arrangement of a `profile_tables` block on the first of its own pages, where
/// the block prints as one page (`ew_reports::profile_tables_on_one_page`, the rule its pagination asks too); `None`
/// for any other page. It is stale when the block's rows change (the colour and size profiles and the print
/// language behind them), when the block or its form changes (the list area it fills) and when the page order
/// moves the page; the memo store tracks each through the reads of `run`.
#[derive(Debug)]
pub struct GeneratedCoverOf;

impl Query for GeneratedCoverOf {
    type Key = PageRef;
    type Value = Option<EmbeddedView>;
    const FAMILY: &'static str = "generated_cover";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PageRef) -> Arc<Option<EmbeddedView>> {
        Arc::new(generated_cover(q, *key))
    }
}

/// Reads the record of a drawn page or a divider for a memo that has nothing to show for it: through the tracked
/// accessor, so that deleting the record marks the memo and the store collects its key (memo keys of deleted
/// records must not accumulate).
fn read_record(q: &Q, key: PageRef) {
    match key {
        PageRef::Drawn(p) => {
            q.pages().get(p);
        }
        PageRef::Divider(s) => {
            q.sections().get(s);
        }
        PageRef::Generated { .. } => {}
    }
}

/// See [`GeneratedCoverOf`].
fn generated_cover(q: &Q, page: PageRef) -> Option<EmbeddedView> {
    let PageRef::Generated {
        block: block_id,
        index,
    } = page
    else {
        read_record(q, page);
        return None;
    };
    if index != 0 || !ew_reports::profile_tables_on_one_page(q, block_id) {
        return None;
    }
    let block = q.report_blocks().get(block_id)?;
    q.get::<PageOrder>(()).generated(page)?;
    let (sheet, area) = frame_sheet_and_area(q, page, !block.caption.is_empty(), !block.legend.is_empty());
    let rect = ew_units::Rect::from_points(
        sheet.unapply(ew_units::Pt2::new(area.left, area.top)),
        sheet.unapply(ew_units::Pt2::new(area.right, area.row_top(area.rows))),
    );
    Some(EmbeddedView {
        rect,
        content: EmbeddedContent::Cover(Box::new(cover_tables(q, block, true))),
    })
}

fn frame_sheet_and_area(
    q: &Q,
    page: PageRef,
    caption: bool,
    legend: bool,
) -> (ew_scene::forms::SheetMap, ew_schema::ListArea) {
    let frame = q.get::<PageFrameOf>(page);
    let sheet = frame
        .as_ref()
        .as_ref()
        .map_or(ew_scene::forms::SheetMap::IDENTITY, |f| {
            ew_scene::forms::SheetMap::of(&f.form)
        });
    let area = frame.as_ref().as_ref().map_or_else(
        || ew_schema::ListArea::house(caption, legend),
        |f| f.form.list_area(f.title_block.as_deref(), caption, legend),
    );
    (sheet, area)
}

/// `page_embedded(page)`: the embedded blocks of a drawn page, each drawn by the scene into its rectangle (see the
/// module documentation). Its own memo: it reads every report block and the rows of the page's blocks.
#[derive(Debug)]
pub struct PageEmbeddedOf;

impl Query for PageEmbeddedOf {
    type Key = Id<Page>;
    type Value = Vec<EmbeddedView>;
    const FAMILY: &'static str = "page_embedded";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Page>) -> Arc<Vec<EmbeddedView>> {
        let page = *key;
        let out = q
            .report_blocks()
            .iter()
            .filter_map(|(_, b)| {
                let embed = b.embedded.as_ref().filter(|e| e.page == page)?;
                let content = if matches!(b.source, ReportSource::Kind(ReportKind::ProfileTables)) {
                    EmbeddedContent::Cover(Box::new(cover_tables(q, b, false)))
                } else {
                    EmbeddedContent::Table(boxed_table(q, b, page))
                };
                Some(EmbeddedView {
                    rect: embed.rect.0,
                    content,
                })
            })
            .collect();
        Arc::new(out)
    }
}

/// The three tables of a `profile_tables` block as printed texts.
fn cover_tables(q: &Q, block: &ReportBlock, show_note: bool) -> CoverTables {
    let set = q.get::<BlockRows>(block.id);
    let opts = RenderOptions {
        lang: ew_derive::print_language(q),
        ..RenderOptions::default()
    };
    let cell = |row: &Row, key: &str| -> String {
        set.column(key)
            .and_then(|i| row.cells.get(i))
            .map(|c| render(q, c, &opts))
            .unwrap_or_default()
    };
    let label = |key: &str| -> String {
        set.column(key)
            .map(|i| ew_derive::text_in(&set.columns[i].label, opts.lang.as_ref()).to_owned())
            .unwrap_or_default()
    };
    let colour_keys = ["voltage_class", "function", "potential_type", "colour"];
    let mut cover = CoverTables {
        show_note,
        ..CoverTables::default()
    };
    cover.colours.header = colour_keys.map(label).to_vec();
    for row in &set.rows {
        let text = cell(row, "voltage_class");
        match (cell(row, "table").as_str(), row.kind) {
            ("colours", RowKind::GroupHeader) => cover.colours.title = text,
            ("control", RowKind::GroupHeader) => cover.control.title = text,
            ("mains", RowKind::GroupHeader) => cover.mains.title = text,
            ("colours", RowKind::GroupFooter) => cover.colours.caption = Some(text),
            ("note", RowKind::GroupFooter) => cover.note = Some(text),
            ("colours", RowKind::Data) => cover
                .colours
                .rows
                .push(colour_keys.map(|k| cell(row, k)).to_vec()),
            ("control", RowKind::Data) => cover
                .control
                .rows
                .push(["colour", "size"].map(|k| cell(row, k)).to_vec()),
            ("mains", RowKind::Data) => cover
                .mains
                .rows
                .push(["colour", "size"].map(|k| cell(row, k)).to_vec()),
            _ => {}
        }
    }
    cover
}

/// The boxed table of an embedded block other than the cover, as printed texts on `page` (see the module
/// documentation).
pub(crate) fn boxed_table(q: &Q, block: &ReportBlock, page: Id<Page>) -> EmbeddedTable {
    boxed_table_of(q, block, &q.get::<BlockRows>(block.id), page)
}

/// [`boxed_table`] of `block` with the rows `set` (a block the project does not hold yet: the legend Add legend would
/// make, whose fit it tries).
pub(crate) fn boxed_table_of(q: &Q, block: &ReportBlock, set: &RowSet, page: Id<Page>) -> EmbeddedTable {
    let layout = match &block.source {
        ReportSource::Kind(kind) => Registry::builtin().get(kind).map(|k| k.embedded_layout()),
        _ => None,
    }
    .unwrap_or_else(|| EmbeddedLayout::every_column(&set.columns));
    // A block's own printed columns replace the kind's (Add legend's description, doc 09 §2.2).
    let layout = if block.columns.is_empty() {
        layout
    } else {
        EmbeddedLayout {
            columns: block.columns.iter().map(|c| (c.key.clone(), c.weight)).collect(),
            ..layout
        }
    };
    let opts = RenderOptions {
        page: Some(PageRef::Drawn(page)),
        lang: ew_derive::print_language(q),
        ..RenderOptions::default()
    };
    let in_lang = |m: &MlText| ew_derive::text_in(m, opts.lang.as_ref()).to_owned();
    // The printed columns: the layout's keys that the row set has, in the layout's order.
    let printed: Vec<(usize, u32)> = layout
        .columns
        .iter()
        .filter_map(|(key, weight)| set.column(key).map(|i| (i, *weight)))
        .collect();
    let columns = printed
        .iter()
        .map(|&(i, weight)| TableColumn {
            header: in_lang(&set.columns[i].label),
            weight,
        })
        .collect();
    let title = if block.title.is_empty() {
        in_lang(&layout.title)
    } else {
        in_lang(&block.title)
    };
    let note = match &set.status {
        RowSetStatus::NotDerived(reason) => Some(in_lang(&reason.words())),
        RowSetStatus::Derived => None,
    };
    let rows = if note.is_some() {
        Vec::new()
    } else {
        set.rows
            .iter()
            .map(|r| {
                let kind = match r.kind {
                    RowKind::Data => TableRowKind::Data,
                    RowKind::Heading | RowKind::GroupHeader | RowKind::GroupFooter => TableRowKind::Heading,
                };
                let cells = match kind {
                    // A heading prints its first cell across the row.
                    TableRowKind::Heading => {
                        r.cells.first().map(|c| render(q, c, &opts)).into_iter().collect()
                    }
                    TableRowKind::Data => printed
                        .iter()
                        .map(|&(i, _)| r.cells.get(i).map(|c| render(q, c, &opts)).unwrap_or_default())
                        .collect(),
                    TableRowKind::Continuation | TableRowKind::HeadingContinuation => Vec::new(),
                };
                // An embedded block draws no back-links: only the connection-point links
                // of a PLC overview box as built (FR-PLC-052), whole-cell, renumbered to their printed position.
                let links = row_links(q, r)
                    .into_iter()
                    .filter(|l| matches!(l.dest, Destination::Cp(_)) && l.span.is_none())
                    .filter_map(|l| {
                        let p = printed.iter().position(|&(i, _)| i == l.column)?;
                        Some(TableLink { column: p, ..l })
                    })
                    .collect();
                TableRow { kind, cells, links }
            })
            .collect()
    };
    // A block with its own printed columns (Add legend's, doc 09 §2.2) is a lookup table (doc 12 §5.4): a column of
    // text (the description) is prose and wraps; of the identifiers the position and the tag give way last, every
    // other first.
    let lookup = (!block.columns.is_empty()).then(|| {
        let rank = |i: usize| match set.columns[i].key.as_str() {
            "pos" => 2,
            "tag" => 1,
            _ => 0,
        };
        let mut order: Vec<usize> = (0..printed.len()).collect();
        order.sort_by_key(|&c| rank(printed[c].0));
        let prose = (0..printed.len())
            .filter(|&c| set.columns[printed[c].0].ty == ew_reports::CellType::Text)
            .collect();
        Lookup { order, prose }
    });
    EmbeddedTable {
        title,
        columns,
        headers: layout.headers,
        flow_columns: layout.flow_columns,
        rows,
        note,
        lookup,
    }
}

/// The drawn row links of a report row on a generated page (FR-REP-042), in the
/// row's link order:
///
/// - `Cp`: the connection point, which the PLC overview sets to the coil of each bound channel (doc 10 §5);
/// - `Page(p)`: the page, when the page order holds it;
/// - `MainRep(d)`: the device's main representation, when it has one;
/// - `Rep(r)`: the representation, when it exists;
/// - `Placement(p)`: the device's footprint on the first panel page that shows its surface; the row is then also where
///   Follow reference from the device lands (`Destination::LegendRow`), on its first printed cell without a link of its own
///   (doc 12 §5.4).
///
/// A link with an `item` covers that page's printed span of a `Folios` cell ([`folios_printed`], the function the
/// printer uses); a page inside a printed run has no span and no link. A link that would not resolve is not drawn:
/// never a dead link.
fn row_links(q: &Q, r: &Row) -> Vec<TableLink> {
    let order = q.get::<PageOrder>(());
    let reps = q.reps();
    let rep = |rid: Id<Representation>| {
        reps.get(rid)
            .filter(|x| order.position(PageRef::Drawn(x.page)).is_some())
            .map(|_| Destination::Representation(rid.as_uuid()))
    };
    let mut spans: BTreeMap<usize, Vec<Option<std::ops::Range<usize>>>> = BTreeMap::new();
    r.links
        .iter()
        .filter_map(|l| {
            let column = usize::from(l.column);
            let dest = match l.target {
                LinkTarget::Cp { function, idx } => {
                    let cp: Id<()> = ew_ids::v5::cp_id(function, u32::from(idx));
                    Some(Destination::Cp(cp.as_uuid()))
                }
                LinkTarget::Page(p) => order.position(p).map(|_| page_destination(p)),
                LinkTarget::MainRep(d) => (*q.get::<MainRep>(d)).and_then(rep),
                LinkTarget::Rep(rid) => rep(rid),
                LinkTarget::Placement(p) => crate::output::panel::placement_page(q, p)
                    .filter(|page| order.position(PageRef::Drawn(*page)).is_some())
                    .map(|_| Destination::Placement(p.as_uuid())),
                LinkTarget::PartField(p) => q.parts().get(p).map(|_| Destination::Part(p.as_uuid())),
            }?;
            let span = match l.item {
                None => None,
                Some(n) => {
                    let items = spans.entry(column).or_insert_with(|| match r.cells.get(column) {
                        Some(Cell::Folios(ps)) => folios_printed(q, ps).1,
                        _ => Vec::new(),
                    });
                    Some(items.get(usize::from(n))?.clone()?)
                }
            };
            Some(TableLink {
                column,
                span,
                dest,
                target: false,
            })
        })
        .collect()
}

/// The printed table of a generated page (see the module documentation): the lines of its rows and the heading lines
/// above them, broken as its pagination counted them by the list's one measure (`ew_reports::lines::ListMeasureQ`,
/// measured once for every page of the list).
fn table_view(q: &Q, g: &GeneratedPage, page: PageRef) -> TableView {
    let Some(block) = q.report_blocks().get(g.block) else {
        return TableView::default();
    };
    let set = q.get::<BlockRows>(g.block);
    let lang = ew_derive::print_language(q);
    let in_lang = |m: &MlText| ew_derive::text_in(m, lang.as_ref()).to_owned();
    let line = |m: &MlText| (!m.is_empty()).then(|| in_lang(m));
    let caption = line(&block.caption);
    let legend = line(&block.legend);
    let opts = RenderOptions {
        page: Some(page),
        lang: lang.clone(),
        ..RenderOptions::default()
    };
    // The cell the pagination cannot know (`ew_reports::lines::late_column`) is known here: the page measures the list
    // again with it, so that the cell takes part in the list's one size and its columns, and wraps as any other.
    let late = ew_reports::lines::late_column(block, &set);
    let measure = match late {
        None => q.get::<ew_reports::lines::ListMeasureQ>(g.block),
        Some(late) => {
            let cell = |r: &Row, i: usize| match revision_pages(q, r).filter(|_| i == late) {
                Some(pages) => render(q, &pages, &opts),
                None => r.cells.get(i).map(|c| render(q, c, &opts)).unwrap_or_default(),
            };
            let layouts = ew_reports::Layouts::of_block(q, block);
            Arc::new(ew_reports::lines::ListMeasure::of(
                q, block, &set, &layouts, &cell,
            ))
        }
    };
    let columns = measure.table.columns().to_vec();
    if let Some(note) = &g.note {
        return TableView {
            columns,
            rows: Vec::new(),
            note: Some(in_lang(note)),
            caption,
            legend,
            laid: None,
        };
    }
    let end = (g.rows.end as usize).min(set.rows.len());
    let start = (g.rows.start as usize).min(end);
    let leads = measure.leads(&set, u32::try_from(start).unwrap_or(u32::MAX));
    // The links of each printed line.
    let mut links: Vec<Vec<TableLink>> = Vec::new();
    for (r, lines) in set.rows[start..end].iter().zip(&measure.lines[start..end]) {
        let row_links = row_links(q, r);
        // A row that links to a placement is where Follow reference from that device lands (doc 12 §5.4): its first
        // printed cell without a link of its own.
        let placement = r.links.iter().find_map(|l| match l.target {
            LinkTarget::Placement(p) if !measure.per_end => Some(p),
            _ => None,
        });
        for (_, sources) in lines {
            // The links of the printed cells, on the line and in the column that prints them.
            let mut line_links: Vec<TableLink> = row_links
                .iter()
                .filter_map(|l| {
                    let column = sources.iter().position(|s| *s == Some(l.column))?;
                    Some(TableLink { column, ..l.clone() })
                })
                .collect();
            if let Some(p) = placement {
                let free = (0..sources.len())
                    .find(|c| !line_links.iter().any(|l| l.column == *c && l.span.is_none()));
                if let Some(column) = free {
                    line_links.push(TableLink {
                        column,
                        span: None,
                        dest: Destination::LegendRow(p.as_uuid()),
                        target: true,
                    });
                }
            }
            links.push(line_links);
        }
    }
    let (sheet, area) = frame_sheet_and_area(q, page, caption.is_some(), legend.is_some());
    let (mut rows, edges) = measure.table.page(&leads, start..end, &links, &area, sheet);
    if late.is_some() {
        fold_rows(&mut rows, usize::try_from(area.rows).unwrap_or(usize::MAX));
    }
    TableView {
        columns,
        rows,
        note: None,
        caption,
        legend,
        laid: Some((edges, measure.table.size())),
    }
}

/// Folds `rows` into the `capacity` lines of their page where a cell the pagination could not count took more: the last
/// line of the row of the most lines joins the line above it, which is then cut and reported as too long
/// ([`ew_scene::table::TableFinding::Overflow`]), so that no row is lost.
fn fold_rows(rows: &mut Vec<TableRow>, capacity: usize) {
    while rows.len() > capacity {
        let (mut first, mut longest) = (0, (0, 0));
        for (i, row) in rows.iter().enumerate() {
            if !row.kind.is_continuation() {
                first = i;
            }
            if i - first > longest.0 {
                longest = (i - first, i);
            }
        }
        if longest.0 == 0 {
            return;
        }
        let last = rows.remove(longest.1);
        for (above, text) in rows[longest.1 - 1].cells.iter_mut().zip(last.cells) {
            if !text.is_empty() {
                *above = format!("{above} {text}");
            }
        }
    }
}

/// The `pages` cell of a revision overview row at draw time: the revision's `changed_pages`, which
/// sees the page digests and the generated pages the row source inside the pagination cannot
/// (`ew_reports::kinds::revision_rows`); `None` for a row that names no revision.
pub(crate) fn revision_pages(q: &Q, row: &Row) -> Option<Cell> {
    let id = row.id.entities().next()?;
    let rev = q.table::<ew_schema::Revision>().get(Id::from_uuid(id))?;
    Some(Cell::Folios(crate::output::revisions::changed_pages(q, rev)))
}
