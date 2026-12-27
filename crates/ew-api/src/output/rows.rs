// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row exports of a chosen report block (FR-EXT-027):
//! `ew export wires`, `ew export terminals [--strip <tag>]`, `--block <name or id>` on `bom`, `cables`, `wires` and
//! `terminals`, `ew export report --block <name or id> --format csv|pdf`, and `ew export report --kind <kind>`, the
//! whole-project rows of a registered kind ([`RowExport::Kind`]).
//!
//! The rows are a block's rows as its folios print them ([`ew_reports::rows_of`], the BOM in the export's mode through
//! [`ew_reports::arranged`]), written by the one CSV writer of the `ew` dialect ([`ew_reports::csv::rows_csv`]), so
//! `ew export wires` is `expected/csv/wires.csv` byte for byte. Without `--block` the block is the project's
//! page-oriented block of the kind with the lowest first folio (ties by ID), the rule of `ew export cables|bom`.
//!
//! **Naming a block** ([`find_block`]): its ID (any UUID spelling), else its first folio (`908`; a legend list's is
//! its layout page's, `902`), else the printed folio of one of its pages (a legend list's `902.1`). **Terminals**: the
//! rows of each terminal-diagram block are split by strip (a data row's first row-ID component is its strip; a heading
//! row goes with the strip of the next data row); with `--strip <tag>` the output is that strip's rows alone,
//! without it every strip of the blocks in block order, each strip's rows after a
//! heading row `heading,<strip tag>,,…`. Within a block every run of a strip is kept (runs concatenated in row order);
//! a strip a later block lists again keeps the earlier block's rows, and [`RowsCsv::notices`] says so. `--strip`
//! takes a full tag exactly, else the printed tag, and refuses a printed tag two strips share.
//!
//! **The table writers** ([`row_output`]): the same row choice written as XLSX or in a CSV
//! preset. Each row set becomes an [`ew_reports::table::Table`] named by its kind (a strip's by its printed tag) and
//! keyed by what it is: `block:<uuid>` for a block's rows (`kind:terminal_diagram` for the strips of several
//! blocks), `kind:parts_summary/<mode>` for the bill of materials (`parts` or `assembly`), `kind:<name>` for a kind's
//! whole-project rows. The XLSX ([`ew_reports::xlsx::xlsx`]) has one sheet per table, `export terminals` without
//! `--strip` one per strip in the order of the CSV; a preset ([`ew_reports::csv::table_csv`]) writes one table, the
//! strips each after a heading row naming the strip; the default preset `ew` is [`row_export`]'s CSV byte for byte,
//! given another byte-order mark or line end by [`ew_reports::csv::restyle`]. [`sql_table`] is the `ew sql` result as a
//! table (`sql`), [`Session::workbook_meta`] the metadata of a workbook (the project, the session's revision and the
//! store's generation, the export date).

use std::fmt;
use std::sync::Arc;

use ew_derive::layout::block_folio;
use ew_derive::{BomMode, DeviceTag, PageOrder, PageRef, Q, short_tag};
use ew_export::PdfDate;
use ew_ids::Id;
use ew_mltext::LangTag;
use ew_reports::csv::{CsvOptions, Preset, restyle, rows_csv};
use ew_reports::kinds::PartsSummary;
use ew_reports::table::{Table, TableCell, TableColumn, TableRow};
use ew_reports::xlsx::{DateTime, WorkbookMeta};
use ew_reports::{
    Arrangement, Cell, CellType, Registry, Row, RowId, RowKey, RowKind, RowSet, RowSetStatus, arrange,
    arranged, chosen_columns, project_rows, rows_of, with_added_rows,
};
use ew_schema::{AnyId, Device, ReportBlock, ReportColumn, ReportKind, ReportSource, Set};

use crate::Session;

/// What a row export writes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowExport {
    /// The cable list (`ew export cables`, kind `cable_overview_diagrams`).
    Cables,
    /// The bill of materials in a mode (`ew export bom`, kind `parts_summary`).
    Bom(BomMode),
    /// The wire list (`ew export wires`, kind `wire_list`).
    Wires,
    /// The terminal diagrams (`ew export terminals`, kind `terminal_diagram`), one strip or every strip.
    Terminals {
        /// The strip's printed tag (`--strip`); `None`: every strip, each after a heading row.
        strip: Option<String>,
    },
    /// The rows of a block of any kind (`ew export report --format csv`); needs a named block.
    Report,
    /// The whole-project rows of a registered report kind (`ew export report --kind <kind>`): the kind's
    /// [`ew_reports::project_rows`] in its default order, with the rows typed into the project's lists of the kind
    /// and without those left out of them, unsorted by any block; refuses a named block.
    Kind(String),
}

impl RowExport {
    /// The report kind whose block supplies the rows; `None` for [`RowExport::Report`] (any kind) and for
    /// [`RowExport::Kind`] (no block supplies the rows).
    pub fn kind(&self) -> Option<&'static str> {
        match self {
            RowExport::Cables => ReportKind::CableOverviewDiagrams.name(),
            RowExport::Bom(_) => ReportKind::PartsSummary.name(),
            RowExport::Wires => ReportKind::WireList.name(),
            RowExport::Terminals { .. } => ReportKind::TerminalDiagram.name(),
            RowExport::Report | RowExport::Kind(_) => None,
        }
    }
}

/// The CSV of a row export.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowsCsv {
    /// The CSV: the header line, then one line per row.
    pub csv: String,
    /// The rows (data and heading rows, the header line excluded).
    pub rows: usize,
    /// The IDs of the blocks the rows come from, in block order.
    pub blocks: Vec<String>,
    /// The kind of the blocks.
    pub kind: String,
    /// For terminals: the printed tags of the strips written, in output order; else empty.
    pub strips: Vec<String>,
    /// Sentences for the user about rows left out (a strip a later block lists again); the CLI writes each on stderr.
    pub notices: Vec<String>,
}

/// Why a row export could not produce rows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowsError {
    /// The project has no page-oriented report block of the kind.
    NoBlock(&'static str),
    /// No report block has this ID, first folio or page folio.
    UnknownBlock(String),
    /// More than one report block has this first folio (their IDs).
    AmbiguousBlock(String, Vec<String>),
    /// The named block is of another kind.
    WrongKind {
        /// The block as named.
        block: String,
        /// Its kind.
        kind: String,
        /// The kind the export reads.
        want: &'static str,
    },
    /// The block's rows do not derive (the reason).
    NotDerived {
        /// The block's kind.
        kind: String,
        /// Why.
        why: ew_reports::NotDerived,
    },
    /// The kind has no rows of the whole project (its rows are a block's or a strip's).
    NoKindRows(String),
    /// No strip of the terminal diagrams has this tag (the tags there are).
    UnknownStrip(String, Vec<String>),
    /// More than one strip prints this tag (their full tags).
    AmbiguousStrip(String, Vec<String>),
    /// The block has no pages (an embedded block), so it has no folios to write.
    NoPages(String),
    /// Both a block and a kind were given.
    KindAndBlock,
    /// A kind was asked for as pages (`--format pdf`): a kind has pages only through a block.
    KindPages,
    /// No registered report kind has this name (the name, the registered names in order).
    UnknownKind(String, Vec<String>),
    /// `terminal_diagram` lists one strip, so it has no whole-project rows.
    KindOneStrip,
    /// The workbook was not written (a table larger than a sheet).
    Xlsx(ew_reports::xlsx::XlsxError),
}

impl fmt::Display for RowsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RowsError::NoBlock(kind) => write!(f, "the project has no report block of kind `{kind}`"),
            RowsError::UnknownBlock(name) => write!(
                f,
                "no report block `{name}` (name a block by its ID, its first folio or the folio of one of its pages)"
            ),
            RowsError::AmbiguousBlock(name, ids) => write!(
                f,
                "more than one report block has the first folio `{name}` ({}); name it by its ID",
                ids.join(", ")
            ),
            RowsError::WrongKind { block, kind, want } => {
                write!(f, "the report block `{block}` is of kind `{kind}`, not `{want}`")
            }
            RowsError::NotDerived { kind, why } => {
                write!(f, "the rows of the `{kind}` block are not computed ({why})")
            }
            RowsError::NoKindRows(kind) => {
                write!(
                    f,
                    "the rows of the `{kind}` block are not computed (the kind has no whole-project rows)"
                )
            }
            RowsError::UnknownStrip(tag, tags) if tags.is_empty() => {
                write!(f, "no terminal strip `{tag}` in the terminal diagrams")
            }
            RowsError::UnknownStrip(tag, tags) => write!(
                f,
                "no terminal strip `{tag}` in the terminal diagrams (they list {})",
                tags.join(", ")
            ),
            RowsError::AmbiguousStrip(tag, fulls) => write!(
                f,
                "more than one terminal strip has the tag `{tag}` ({}); name it by its full tag",
                fulls.join(", ")
            ),
            RowsError::NoPages(block) => write!(f, "the report block `{block}` has no pages"),
            RowsError::KindAndBlock => write!(f, "give `--block` or `--kind`, not both"),
            RowsError::KindPages => write!(
                f,
                "`--kind` exports rows: a kind has pages only through a block, use `--block <block> --format pdf`"
            ),
            RowsError::UnknownKind(name, names) => write!(
                f,
                "unknown report kind `{name}`; the kinds of this build are: {}",
                names.join(", ")
            ),
            RowsError::KindOneStrip => {
                write!(f, "`terminal_diagram` lists one strip: use `ew export terminals`")
            }
            RowsError::Xlsx(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for RowsError {}

/// The kind name of a block's source (`sql_query` for a user SQL report, `unknown` for a source of a newer format).
pub fn block_kind(b: &ReportBlock) -> &'static str {
    match &b.source {
        ReportSource::Kind(k) => k.name().unwrap_or("unknown"),
        ReportSource::SqlQuery(_) => "sql_query",
        ReportSource::Unknown(_) => "unknown",
    }
}

/// The report block `name` names: its ID (any UUID spelling), else its first folio (a legend list's is its layout
/// page's, `902`: [`ew_derive::layout::block_folio`]), else the printed folio of one of its pages (`902.1`).
///
/// # Errors
///
/// [`RowsError::UnknownBlock`] when none matches; [`RowsError::AmbiguousBlock`] when two blocks share the first folio.
pub fn find_block(q: &Q, name: &str) -> Result<(Id<ReportBlock>, Arc<ReportBlock>), RowsError> {
    let blocks = q.report_blocks();
    if let Ok(id) = Id::<ReportBlock>::parse_lenient(name) {
        return blocks
            .get(id)
            .map(|b| (id, Arc::clone(b)))
            .ok_or_else(|| RowsError::UnknownBlock(name.to_owned()));
    }
    let matching: Vec<(Id<ReportBlock>, Arc<ReportBlock>)> = blocks
        .iter()
        .filter(|(_, b)| block_folio(q, b).0.is_some_and(|n| n.to_string() == name))
        .map(|(id, b)| (id, Arc::clone(b)))
        .collect();
    // A block whose pages follow another page (a legend list's 902.1, doc 12 §5.4) is named by a printed folio.
    let printed = || match q.get::<PageOrder>(()).by_folio(name).map(|e| e.page) {
        Some(PageRef::Generated { block, .. }) => blocks
            .get(block)
            .map(|b| (block, Arc::clone(b)))
            .ok_or_else(|| RowsError::UnknownBlock(name.to_owned())),
        _ => Err(RowsError::UnknownBlock(name.to_owned())),
    };
    match matching.as_slice() {
        [] => printed(),
        [one] => Ok(one.clone()),
        many => Err(RowsError::AmbiguousBlock(
            name.to_owned(),
            many.iter().map(|(id, _)| id.to_string()).collect(),
        )),
    }
}

/// The page-oriented blocks of `kind`, by first folio, then ID.
fn blocks_of_kind(q: &Q, kind: &str) -> Vec<(Id<ReportBlock>, Arc<ReportBlock>)> {
    let mut found: Vec<(Id<ReportBlock>, Arc<ReportBlock>)> = q
        .report_blocks()
        .iter()
        .filter(|(_, b)| b.embedded.is_none() && block_kind(b) == kind)
        .map(|(id, b)| (id, Arc::clone(b)))
        .collect();
    found.sort_by_key(|(id, b)| (block_folio(q, b).0.unwrap_or(u32::MAX), *id));
    found
}

/// A derived row set, or why not.
fn derived(set: RowSet, kind: &str) -> Result<RowSet, RowsError> {
    match &set.status {
        RowSetStatus::Derived => Ok(set),
        RowSetStatus::NotDerived(reason) => Err(RowsError::NotDerived {
            kind: kind.to_owned(),
            why: reason.clone(),
        }),
    }
}

/// The rows a row export writes, before a writer: the block's (or kind's) row set, one strip's, or every strip's.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Body {
    /// A whole row set.
    Whole(RowSet),
    /// One strip's rows (`--strip`) and its tag as the file prints it.
    Strip(RowSet, String),
    /// Every strip: the blocks' columns (no rows), and each strip's tag as the file prints it and its rows, in output order.
    Strips(RowSet, Vec<(String, Vec<Row>)>),
}

/// The row choice of a row export, with what the writers and the summaries name.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Chosen {
    /// The rows.
    body: Body,
    /// The kind of the blocks (or the kind of `--kind`).
    kind: String,
    /// The IDs of the blocks the rows come from, in block order.
    blocks: Vec<String>,
    /// The table's key.
    key: String,
    /// Sentences about rows left out.
    notices: Vec<String>,
    /// The columns chosen for the project's list, which a list for people has ([`list_output`]).
    own: Vec<ReportColumn>,
}

/// The rows of `what`, from the block `block` names or, without one, the default block of the kind; for
/// [`RowExport::Kind`] the kind's whole-project rows.
///
/// The `pages` cell of every data row of a `revision_overview` row set is the revision's changed pages as folio 911
/// draws them, for a block and a kind alike.
///
/// # Errors
///
/// [`RowsError`]: no block of the kind, an unknown, ambiguous or wrong-kind block, rows that do not derive, an unknown
/// strip. [`RowExport::Report`] without a block is [`RowsError::UnknownBlock`] of the empty name. [`RowExport::Kind`]
/// with a block is [`RowsError::KindAndBlock`]; an unregistered name [`RowsError::UnknownKind`]; `terminal_diagram`
/// [`RowsError::KindOneStrip`].
pub fn row_export(q: &Q, what: &RowExport, block: Option<&str>) -> Result<RowsCsv, RowsError> {
    let marked = q.in_mark(Preset::Ew.decimal_comma());
    let q = marked.as_ref().unwrap_or(q);
    let chosen = choose(q, what, block)?;
    let (csv, rows) = ew_csv(q, &chosen.body);
    let strips = match &chosen.body {
        Body::Whole(_) => Vec::new(),
        Body::Strip(_, tag) => vec![tag.clone()],
        Body::Strips(_, strips) => strips.iter().map(|(tag, _)| tag.clone()).collect(),
    };
    Ok(RowsCsv {
        csv,
        rows,
        blocks: chosen.blocks,
        kind: chosen.kind,
        strips,
        notices: chosen.notices,
    })
}

/// The row choice of `what` (see [`row_export`]).
fn choose(q: &Q, what: &RowExport, block: Option<&str>) -> Result<Chosen, RowsError> {
    if let RowExport::Kind(name) = what {
        if block.is_some() {
            return Err(RowsError::KindAndBlock);
        }
        return kind_rows(q, name);
    }
    let chosen: Vec<(Id<ReportBlock>, Arc<ReportBlock>)> = match (block, what.kind()) {
        (Some(name), want) => {
            let (id, b) = find_block(q, name)?;
            if let Some(want) = want
                && block_kind(&b) != want
            {
                return Err(RowsError::WrongKind {
                    block: name.to_owned(),
                    kind: block_kind(&b).to_owned(),
                    want,
                });
            }
            vec![(id, b)]
        }
        (None, Some(kind)) => {
            let all = blocks_of_kind(q, kind);
            match what {
                RowExport::Terminals { .. } if !all.is_empty() => all,
                _ => all.into_iter().take(1).collect(),
            }
        }
        (None, None) => return Err(RowsError::UnknownBlock(String::new())),
    };
    let Some((first_id, first)) = chosen.first().cloned() else {
        return Err(RowsError::NoBlock(what.kind().unwrap_or("unknown")));
    };
    let kind = block_kind(&first).to_owned();
    let blocks: Vec<String> = chosen.iter().map(|(id, _)| id.to_string()).collect();
    let block_key = format!("block:{first_id}");
    match what {
        RowExport::Terminals { strip } => {
            let key = if chosen.len() == 1 {
                block_key
            } else {
                format!("kind:{kind}")
            };
            let (body, notices) = terminals(q, &chosen, strip.as_deref(), &kind)?;
            Ok(Chosen {
                body,
                kind,
                blocks,
                key,
                notices,
                own: first.columns.clone(),
            })
        }
        RowExport::Bom(mode) => {
            let set = chosen_columns(&first.columns, derived(bom_set(q, &first, *mode), &kind)?);
            let mode = match mode {
                BomMode::Assembly => "assembly",
                _ => "parts",
            };
            Ok(whole(
                q,
                set,
                kind,
                blocks,
                format!("kind:parts_summary/{mode}"),
                &first.columns,
            ))
        }
        RowExport::Cables | RowExport::Wires | RowExport::Report => {
            let set = derived((*rows_of(q, first_id)).clone(), &kind)?;
            Ok(whole(q, set, kind, blocks, block_key, &first.columns))
        }
        RowExport::Kind(_) => Err(RowsError::KindAndBlock),
    }
}

/// The project's parts in `mode` as the parts list `block` has them: with the rows typed into it, without those a person
/// left out of it, in its sorting and grouping.
fn bom_set(q: &Q, block: &ReportBlock, mode: BomMode) -> RowSet {
    arranged(
        q,
        block,
        with_added_rows(q, PartsSummary.rows_in_mode(q, mode), [block]),
    )
}

/// The component parts list's columns, each its heading in every language, and its data rows as their printed cells:
/// what the part card and the part dialog compare before and after a change (doc 07 §5.11); empty where the project
/// has no parts list to derive.
pub(crate) fn bom_rows(q: &Q) -> (Vec<ew_mltext::MlText>, Vec<Vec<String>>) {
    let blocks = blocks_of_kind(q, "parts_summary");
    let Some(set) = (blocks.first()).map(|(_, b)| bom_set(q, b, BomMode::Component)) else {
        return (Vec::new(), Vec::new());
    };
    if !set.is_derived() {
        return (Vec::new(), Vec::new());
    }
    let rows = (0..set.rows.len())
        .filter(|i| set.rows[*i].kind == RowKind::Data)
        .map(|i| ew_reports::csv::row_texts(q, &set, i))
        .collect();
    (set.columns.iter().map(|c| c.label.clone()).collect(), rows)
}

/// The CSV of the `ew` dialect of `body` and its row count (a strip's heading row included).
fn ew_csv(q: &Q, body: &Body) -> (String, usize) {
    match body {
        Body::Whole(set) | Body::Strip(set, _) => (rows_csv(q, set), set.rows.len()),
        Body::Strips(template, strips) => {
            let set = strips_rows(template, strips);
            (rows_csv(q, &set), set.rows.len())
        }
    }
}

/// Every strip's rows after a heading row whose first cell is the strip's tag, as one row set of `template`'s columns:
/// what the one CSV of every strip writes.
fn strips_rows(template: &RowSet, strips: &[(String, Vec<Row>)]) -> RowSet {
    let mut rows = Vec::new();
    for (tag, strip) in strips {
        let mut cells = vec![Cell::Empty; template.columns.len()];
        if let Some(first) = cells.first_mut() {
            *first = Cell::Ident(tag.clone());
        }
        rows.push(Row {
            id: RowId(vec![RowKey::Name("strip".to_owned())]),
            kind: RowKind::Heading,
            cells,
            links: Vec::new(),
            sources: Vec::new(),
        });
        rows.extend(strip.iter().cloned());
    }
    with_rows(template, rows)
}

/// `template` with `rows` and no groups.
fn with_rows(template: &RowSet, rows: Vec<Row>) -> RowSet {
    let mut set = template.clone();
    set.rows = rows;
    set.groups = Vec::new();
    set
}

/// The registered report kinds of this build, in name order: the names [`RowExport::Kind`] takes.
pub fn report_kinds() -> Vec<&'static str> {
    Registry::builtin().names().collect()
}

/// The registered report kinds that Output ▸ Reports ▸ Report block… offers (`ReportKindDef::offered`), in name order.
pub fn page_report_kinds() -> Vec<&'static str> {
    let registry = Registry::builtin();
    registry
        .names()
        .filter(|n| registry.by_name(n).is_some_and(|k| k.offered()))
        .collect()
}

/// The whole project's rows of `kind` with those typed into its lists and without those a person left out of them
/// (`ReportBlock.manual`; of several lists of the kind, what each of them leaves out): what a file of the kind holds.
/// `None` for a kind without rows of the whole project.
pub(crate) fn file_rows(q: &Q, kind: &ReportKind) -> Option<RowSet> {
    let rows = project_rows(q, kind, None)?;
    // A table of contents takes no rows of one's own.
    if !rows.is_derived() || *kind == ReportKind::Toc {
        return Some(rows);
    }
    let blocks = kind.name().map(|k| blocks_of_kind(q, k)).unwrap_or_default();
    let rows = with_added_rows(q, rows, blocks.iter().map(|(_, b)| &**b));
    let nowhere = |id: &AnyId| {
        (blocks.iter()).all(|(_, b)| b.manual.exclude.contains(id) && !b.manual.include.contains(id))
    };
    let first = blocks.first().map(|(_, b)| b.manual.exclude.as_slice());
    let exclude: Set<AnyId> = (first.unwrap_or_default().iter().copied())
        .filter(nowhere)
        .collect();
    if exclude.is_empty() {
        return Some(rows);
    }
    let how = Arrangement {
        sort: &[],
        group: None,
        include: &Set::default(),
        exclude: &exclude,
        heading: ew_derive::ResolvedStructure::default(),
    };
    Some(arrange(q, rows, &how))
}

/// The rows of the registered kind `name` ([`file_rows`]), with the columns chosen for its first list.
fn kind_rows(q: &Q, name: &str) -> Result<Chosen, RowsError> {
    let registry = Registry::builtin();
    let Some(def) = registry.by_name(name) else {
        return Err(RowsError::UnknownKind(
            name.to_owned(),
            registry.names().map(str::to_owned).collect(),
        ));
    };
    if def.kind() == ReportKind::TerminalDiagram {
        return Err(RowsError::KindOneStrip);
    }
    let set = file_rows(q, &def.kind()).ok_or_else(|| RowsError::NoKindRows(name.to_owned()))?;
    let set = derived(set, name)?;
    let first = blocks_of_kind(q, name).into_iter().next();
    let own = first.map(|(_, b)| b.columns.clone()).unwrap_or_default();
    let key = format!("kind:{name}");
    Ok(whole(q, set, name.to_owned(), Vec::new(), key, &own))
}

/// `set` with the `pages` cell of every data row of a `revision_overview` row set replaced by the revision's changed
/// pages, through the function folio 911's drawn cell uses; `None` for any other kind.
fn with_revision_pages(q: &Q, set: &RowSet, kind: &str) -> Option<RowSet> {
    if Some(kind) != ReportKind::RevisionOverview.name() {
        return None;
    }
    let column = set.column("pages")?;
    let mut set = set.clone();
    for row in set.rows.iter_mut().filter(|r| r.kind == RowKind::Data) {
        if let Some(pages) = super::view::revision_pages(q, row)
            && let Some(cell) = row.cells.get_mut(column)
        {
            *cell = pages;
        }
    }
    Some(set)
}

/// The choice of a whole row set (a revision overview's with its changed pages).
fn whole(q: &Q, set: RowSet, kind: String, blocks: Vec<String>, key: String, own: &[ReportColumn]) -> Chosen {
    let set = with_revision_pages(q, &set, &kind).unwrap_or(set);
    Chosen {
        body: Body::Whole(set),
        kind,
        blocks,
        key,
        notices: Vec::new(),
        own: own.to_vec(),
    }
}

/// The strip of a data row: its first row-ID component.
fn row_strip(row: &Row) -> Option<Id<Device>> {
    match row.id.0.first() {
        Some(RowKey::Entity(u)) => Some(Id::from_uuid(*u)),
        _ => None,
    }
}

/// The rows of `set` split by strip, in row order; a heading row goes with the next data row's strip (else the last).
fn split_by_strip(set: &RowSet) -> Vec<(Id<Device>, Vec<Row>)> {
    let mut out: Vec<(Id<Device>, Vec<Row>)> = Vec::new();
    let mut pending: Vec<Row> = Vec::new();
    for row in &set.rows {
        let strip = (row.kind == RowKind::Data).then(|| row_strip(row)).flatten();
        let Some(strip) = strip else {
            pending.push(row.clone());
            continue;
        };
        match out.last_mut() {
            Some((s, rows)) if *s == strip => {
                rows.append(&mut pending);
                rows.push(row.clone());
            }
            _ => {
                let mut rows = std::mem::take(&mut pending);
                rows.push(row.clone());
                out.push((strip, rows));
            }
        }
    }
    if let Some((_, rows)) = out.last_mut() {
        rows.append(&mut pending);
    }
    out
}

/// The strips of the terminal blocks, each once (part 3, finding 3).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct GatheredStrips {
    /// Each strip with the label of the block its rows come from and its rows: every run of the strip in that
    /// block, concatenated in the block's row order. In order of first appearance, block by block.
    strips: Vec<(Id<Device>, String, Vec<Row>)>,
    /// A strip that a later block lists again, with that block's label: its rows there are left out.
    repeats: Vec<(Id<Device>, String)>,
}

/// The strips of `blocks` (each block's label, its first folio, and its rows): within a block every run of a strip
/// is kept, runs concatenated; a strip a later block lists again keeps the earlier block's rows and is a repeat.
fn gather_strips(blocks: &[(String, &RowSet)]) -> GatheredStrips {
    let mut out = GatheredStrips::default();
    for (label, set) in blocks {
        let mut here: Vec<(Id<Device>, Vec<Row>)> = Vec::new();
        for (s, mut rows) in split_by_strip(set) {
            match here.iter_mut().find(|(t, _)| *t == s) {
                Some((_, kept)) => kept.append(&mut rows),
                None => here.push((s, rows)),
            }
        }
        for (s, rows) in here {
            if out.strips.iter().any(|(t, _, _)| *t == s) {
                out.repeats.push((s, label.clone()));
            } else {
                out.strips.push((s, label.clone(), rows));
            }
        }
    }
    out
}

/// The one strip `tag` names among `tags` (each strip's printed and full tag): the full tag exactly, else the printed
/// tag; `None` when no strip has it.
///
/// # Errors
///
/// [`RowsError::AmbiguousStrip`] when two strips print the tag (their full tags).
pub(super) fn pick_strip(tag: &str, tags: &[(String, String)]) -> Result<Option<usize>, RowsError> {
    if let Some(i) = tags.iter().position(|(_, full)| full == tag) {
        return Ok(Some(i));
    }
    let printed: Vec<usize> = (0..tags.len()).filter(|&i| tags[i].0 == tag).collect();
    match printed.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(*one)),
        many => Err(RowsError::AmbiguousStrip(
            tag.to_owned(),
            many.iter().map(|&i| tags[i].1.clone()).collect(),
        )),
    }
}

/// The full tag of a strip (`=P01+L1-X1`).
fn strip_full_tag(q: &Q, strip: Id<Device>) -> String {
    q.get::<DeviceTag>(strip)
        .as_ref()
        .as_ref()
        .map(|t| t.full.clone())
        .unwrap_or_default()
}

/// How the notices name a terminal diagram block: by its first folio, or in words when it has none.
fn block_label(first_folio: Option<u32>) -> String {
    first_folio.map_or_else(
        || "a terminal diagram block without a folio".to_owned(),
        |n| format!("the block on folio {n}"),
    )
}

/// The notice for a strip a later block lists again: its rows there are left out.
fn repeat_notice(tag: &str, later: &str, from: &str) -> String {
    format!("{tag} is also in {later}; its rows come from {from}.")
}

/// The terminal rows of `chosen`'s blocks: one strip (`--strip`) or every strip; with the notices of strips a later
/// block lists again.
fn terminals(
    q: &Q,
    chosen: &[(Id<ReportBlock>, Arc<ReportBlock>)],
    strip: Option<&str>,
    kind: &str,
) -> Result<(Body, Vec<String>), RowsError> {
    let mut sets: Vec<(String, RowSet)> = Vec::with_capacity(chosen.len());
    for (id, b) in chosen {
        let label = block_label(b.first_folio);
        sets.push((label, derived((*rows_of(q, *id)).clone(), kind)?));
    }
    let Some((_, template)) = sets.first() else {
        return Err(RowsError::NoBlock(
            ReportKind::TerminalDiagram.name().unwrap_or_default(),
        ));
    };
    let gathered = gather_strips(&sets.iter().map(|(l, s)| (l.clone(), s)).collect::<Vec<_>>());
    // Every strip once, in block order, with its printed tag and the block its rows come from.
    let strips: Vec<(Id<Device>, String, String, Vec<Row>)> = gathered
        .strips
        .into_iter()
        .map(|(s, label, rows)| (s, short_tag(q, s), label, rows))
        .collect();
    let notices_of = |only: Option<Id<Device>>| -> Vec<String> {
        gathered
            .repeats
            .iter()
            .filter(|(s, _)| only.is_none_or(|o| o == *s))
            .filter_map(|(s, later)| {
                let (_, tag, from, _) = strips.iter().find(|(t, _, _, _)| t == s)?;
                Some(repeat_notice(tag, later, from))
            })
            .collect()
    };
    // The strip as the file names it, which has no heading: with its location (doc 09 §3.6).
    let named = |s| ew_derive::list_tag(q, s, None, &ew_derive::ResolvedStructure::default());
    if let Some(tag) = strip {
        let tags: Vec<(String, String)> = strips
            .iter()
            .map(|(s, t, _, _)| {
                let named = named(*s);
                // As the file of every strip names it, else its short tag.
                (
                    if named == tag { named } else { t.clone() },
                    strip_full_tag(q, *s),
                )
            })
            .collect();
        let Some(i) = pick_strip(tag, &tags)? else {
            return Err(RowsError::UnknownStrip(
                tag.to_owned(),
                strips.into_iter().map(|(_, t, _, _)| t).collect(),
            ));
        };
        let (id, _, _, rows) = strips[i].clone();
        let notices = notices_of(Some(id));
        return Ok((Body::Strip(with_rows(template, rows), named(id)), notices));
    }
    let notices = notices_of(None);
    let empty = with_rows(template, Vec::new());
    let strips = strips
        .into_iter()
        .map(|(s, _, _, rows)| (named(s), rows))
        .collect();
    Ok((Body::Strips(empty, strips), notices))
}

/// How a row export is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowsFormat {
    /// CSV in a preset ([`Preset::Ew`]: [`row_export`]'s CSV).
    Csv(CsvOptions),
    /// An XLSX workbook with this metadata.
    Xlsx(WorkbookMeta),
}

/// What a row export wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowsOutput {
    /// The CSV text.
    Csv(String),
    /// The workbook's bytes.
    Xlsx(Vec<u8>),
}

/// A row export in a format ([`row_output`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowsFile {
    /// The file.
    pub output: RowsOutput,
    /// The rows written (data and heading rows, the header excluded; in a CSV of every strip, each strip's heading
    /// row too).
    pub rows: usize,
    /// The IDs of the blocks the rows come from, in block order (empty for a kind).
    pub blocks: Vec<String>,
    /// The kind of the blocks.
    pub kind: String,
    /// For terminals: the printed tags of the strips written, in output order; else empty.
    pub strips: Vec<String>,
    /// Sentences for the user about rows left out (a strip a later block lists again).
    pub notices: Vec<String>,
    /// The table's key: `_ew`'s `table`.
    pub table: String,
}

/// The rows of `what` (as [`row_export`] chooses them) written in `format`.
///
/// # Errors
///
/// As [`row_export`]; [`RowsError::Xlsx`] for a table larger than a sheet.
pub fn row_output(
    q: &Q,
    what: &RowExport,
    block: Option<&str>,
    format: &RowsFormat,
) -> Result<RowsFile, RowsError> {
    // A CSV's mark is its preset's; an Excel file's the project's, as its page.
    let marked = match format {
        RowsFormat::Csv(options) => q.in_mark(options.preset.decimal_comma()),
        RowsFormat::Xlsx(_) => None,
    };
    let q = marked.as_ref().unwrap_or(q);
    let chosen = choose(q, what, block)?;
    let strips = match &chosen.body {
        Body::Whole(_) => Vec::new(),
        Body::Strip(_, tag) => vec![tag.clone()],
        Body::Strips(_, strips) => strips.iter().map(|(tag, _)| tag.clone()).collect(),
    };
    let (output, rows) = match format {
        RowsFormat::Csv(options) if options.preset == Preset::Ew => {
            let (csv, rows) = ew_csv(q, &chosen.body);
            (
                RowsOutput::Csv(restyle(&csv, options.writes_bom(), options.writes_line_end())),
                rows,
            )
        }
        RowsFormat::Csv(options) => {
            let table = one_table(q, &chosen, None);
            let csv = ew_reports::csv::table_csv(&table, options);
            (RowsOutput::Csv(csv), table.rows.len())
        }
        RowsFormat::Xlsx(meta) => {
            // An Excel file is read by people: in the project's language, as the list's page (doc 09 §3.8).
            let tables = sheets(q, &chosen, ew_derive::print_language(q).as_ref());
            let rows = tables.iter().map(|t| t.rows.len()).sum();
            let bytes =
                ew_reports::xlsx::xlsx(&tables, &with_base_digest(meta, &tables)).map_err(RowsError::Xlsx)?;
            (RowsOutput::Xlsx(bytes), rows)
        }
    };
    Ok(RowsFile {
        output,
        rows,
        blocks: chosen.blocks,
        kind: chosen.kind,
        strips,
        notices: chosen.notices,
        table: chosen.key,
    })
}

/// The form of a list for people ([`list_output`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListFormat {
    /// A CSV in a preset, in the project's language under English headings.
    Csv(CsvOptions),
    /// An Excel file in the project's language, dated by this date.
    Xlsx(DateTime),
}

/// A list for people (Export list…, the package's lists; doc 13-package §8.2): the rows [`row_output`] chooses, with
/// the columns their page prints (`ew_reports::printed`: the block's own, else the kind's printed ones) and those its
/// kind files beside them (`ew_reports::in_file`: the order list's Category) under the page's headings, one row per row; a CSV in its preset, or an Excel file in the project's language without the round
/// trip's `id` column and sheets (`ew_reports::xlsx::list_xlsx`), which Export table… and `ew export report --format
/// xlsx` keep.
///
/// # Errors
///
/// As [`row_output`].
pub fn list_output(
    q: &Q,
    what: &RowExport,
    block: Option<&str>,
    format: &ListFormat,
) -> Result<RowsFile, RowsError> {
    let marked = match format {
        ListFormat::Csv(options) => q.in_mark(options.preset.decimal_comma()),
        ListFormat::Xlsx(_) => None,
    };
    let q = marked.as_ref().unwrap_or(q);
    let chosen = choose(q, what, block)?;
    let kind = ReportKind::from_name(&chosen.kind);
    let lang = match format {
        ListFormat::Csv(_) => None,
        ListFormat::Xlsx(_) => ew_derive::print_language(q),
    };
    let table = |set: &RowSet, name: &str| {
        let printed = ew_reports::in_file(&chosen.own, kind.as_ref(), set);
        Table::printed(q, set, &printed, name, &chosen.key, lang.as_ref())
    };
    // The CSV's table and a list's sheet in a language without the list's name keep the kind's identifier; an Excel
    // sheet is named as Report block… names its list, in the project's language (decision 26).
    let whole = match format {
        ListFormat::Csv(_) => chosen.kind.clone(),
        ListFormat::Xlsx(_) => {
            let tag = ew_l10n::render::language_for(lang.as_ref(), &crate::catalogue().tags()).to_owned();
            ew_reports::words::kind_name(&chosen.kind, &tag).unwrap_or_else(|| chosen.kind.clone())
        }
    };
    let tables: Vec<Table> = match (&chosen.body, format) {
        (Body::Whole(set), _) => vec![table(set, &whole)],
        (Body::Strip(set, tag), _) => vec![table(set, tag)],
        (Body::Strips(template, strips), ListFormat::Csv(_)) => {
            vec![table(&strips_rows(template, strips), &chosen.kind)]
        }
        (Body::Strips(template, strips), ListFormat::Xlsx(_)) => strips
            .iter()
            .map(|(tag, rows)| table(&with_rows(template, rows.clone()), tag))
            .collect(),
    };
    let rows = tables.iter().map(|t| t.rows.len()).sum();
    let output = match format {
        ListFormat::Csv(options) => RowsOutput::Csv(
            tables
                .first()
                .map_or_else(String::new, |t| ew_reports::csv::table_csv(t, options)),
        ),
        ListFormat::Xlsx(date) => {
            RowsOutput::Xlsx(ew_reports::xlsx::list_xlsx(&tables, *date).map_err(RowsError::Xlsx)?)
        }
    };
    let strips = match &chosen.body {
        Body::Whole(_) => Vec::new(),
        Body::Strip(_, tag) => vec![tag.clone()],
        Body::Strips(_, strips) => strips.iter().map(|(tag, _)| tag.clone()).collect(),
    };
    Ok(RowsFile {
        output,
        rows,
        blocks: chosen.blocks,
        kind: chosen.kind,
        strips,
        notices: chosen.notices,
        table: chosen.key,
    })
}

/// `meta` with the digest of the first table's `_ew_base` sheet when it has an editable column (
/// the writer takes no hash), on a clone.
pub fn with_base_digest(meta: &WorkbookMeta, tables: &[Table]) -> WorkbookMeta {
    let mut meta = meta.clone();
    meta.base_sha256 = tables
        .first()
        .filter(|t| t.columns.iter().any(|c| c.editable))
        .map(|t| sha256_hex(ew_reports::xlsx::base_text(t).as_bytes()));
    meta
}

/// The lowercase-hex SHA-256 of `bytes`.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The table of a row set of `kind` in the language `lang`, its editable columns marked: `io_list`'s round-trip columns,
/// every other kind's columns read-only.
fn kind_table(q: &Q, set: &RowSet, name: &str, key: &str, kind: &str, lang: Option<&LangTag>) -> Table {
    let mut table = Table::from_rowset(q, set, name, key, lang);
    if Some(kind) == ReportKind::IoList.name() {
        for c in &mut table.columns {
            c.editable = super::table_io::IO_LIST_ROUTES
                .iter()
                .any(|(k, _, _)| *k == c.key);
        }
    }
    table
}

/// The sheets of a choice in the language `lang`: one table, or one per strip named by its printed tag.
fn sheets(q: &Q, chosen: &Chosen, lang: Option<&LangTag>) -> Vec<Table> {
    match &chosen.body {
        Body::Whole(set) => vec![kind_table(q, set, &chosen.kind, &chosen.key, &chosen.kind, lang)],
        Body::Strip(set, tag) => vec![Table::from_rowset(q, set, tag, &chosen.key, lang)],
        Body::Strips(template, strips) => strips
            .iter()
            .map(|(tag, rows)| {
                Table::from_rowset(q, &with_rows(template, rows.clone()), tag, &chosen.key, lang)
            })
            .collect(),
    }
}

/// The report table of a key as `ew export` writes it (the round trip's current table): `block:<uuid>` a
/// block's rows, `kind:parts_summary/<mode>` the bill of materials of the default block, `kind:terminal_diagram` every
/// strip, `kind:<name>` a kind's whole-project rows; one table in the language `lang`, as a preset CSV holds it
/// (`None`) or an Excel file (the project's language).
///
/// # Errors
///
/// As [`row_output`] for the key's rows; [`RowsError::UnknownBlock`] for a key of another form.
pub(super) fn report_table(q: &Q, key: &str, lang: Option<&LangTag>) -> Result<Table, RowsError> {
    let (what, block) = if let Some(block) = key.strip_prefix("block:") {
        (RowExport::Report, Some(block))
    } else if let Some(mode) = key.strip_prefix("kind:parts_summary/") {
        let mode = if mode == "assembly" {
            BomMode::Assembly
        } else {
            BomMode::Component
        };
        (RowExport::Bom(mode), None)
    } else if key == "kind:terminal_diagram" {
        (RowExport::Terminals { strip: None }, None)
    } else if let Some(kind) = key.strip_prefix("kind:") {
        (RowExport::Kind(kind.to_owned()), None)
    } else {
        return Err(RowsError::UnknownBlock(key.to_owned()));
    };
    Ok(one_table(q, &choose(q, &what, block)?, lang))
}

/// The one table of a choice in the language `lang` (a CSV's: `None`): every strip's rows after a heading row whose
/// first cell is the strip's tag.
fn one_table(q: &Q, chosen: &Chosen, lang: Option<&LangTag>) -> Table {
    match &chosen.body {
        Body::Whole(_) | Body::Strip(..) => sheets(q, chosen, lang).remove(0),
        Body::Strips(template, strips) => {
            Table::from_rowset(q, &strips_rows(template, strips), &chosen.kind, &chosen.key, lang)
        }
    }
}

/// The `ew sql` result as a table (key `sql`, never re-importable): one column per result column, a
/// number column when every value that is not `NULL` is a number; an integer and a finite real are number cells (a
/// real in its shortest form), `NULL` an empty text, a blob its `x'…'` text. The rows have no ID.
pub fn sql_table(set: &crate::sql::ResultSet) -> Table {
    use crate::sql::Value;
    let number = |v: &Value| match v {
        Value::Integer(i) => Some(i.to_string()),
        Value::Real(r) if r.is_finite() => Some(format!("{r}")),
        _ => None,
    };
    let columns = set
        .columns
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let values: Vec<&Value> = set
                .rows
                .iter()
                .filter_map(|r| r.get(i))
                .filter(|v| **v != Value::Null)
                .collect();
            let numeric = !values.is_empty() && values.iter().all(|v| number(v).is_some());
            TableColumn {
                key: name.clone(),
                label: name.clone(),
                cell: if numeric { CellType::Number } else { CellType::Text },
                editable: false,
            }
        })
        .collect();
    Table {
        name: "sql".to_owned(),
        key: "sql".to_owned(),
        columns,
        rows: set
            .rows
            .iter()
            .map(|r| TableRow {
                id: None,
                heading: false,
                cells: r
                    .iter()
                    .map(|v| number(v).map_or_else(|| TableCell::Text(v.text()), TableCell::Number))
                    .collect(),
            })
            .collect(),
    }
}

impl Session {
    /// The metadata of a workbook exported from this session: the project's ID, the session's
    /// revision, the store's generation (`None` without a store), this program's version, and the export date: `date`
    /// (the CLI's `SOURCE_DATE_EPOCH`), else the model's edited date, else its created date, else 1980-01-01, as the
    /// PDF's (doc 09 §4.3 rule 1).
    pub fn workbook_meta(&self, date: Option<PdfDate>) -> WorkbookMeta {
        let q = self.query();
        let d = date.unwrap_or_else(|| super::model_date(&q));
        WorkbookMeta {
            date: DateTime {
                year: d.year,
                month: d.month,
                day: d.day,
                hour: d.hour,
                minute: d.minute,
                second: d.second,
            },
            project: q.project().id.to_string(),
            rev: self.world().rev.0,
            generation: self.store().map(ew_store::Store::generation),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            base_sha256: None,
        }
    }
}

/// A workbook as text, through the round trip's reader: for each sheet in workbook order (hidden
/// ones included) a line `[<name>]`, then its rows as the reader gives them, the header row first, each row's cell
/// texts joined by tabs (`\`, tab, LF and CR in a cell written `\\`, `\t`, `\n`, `\r`), LF line ends. A sheet's rows are
/// as wide as its first; the round trip's sheets `_ew` and `_ew_base` are written as they are.
///
/// # Errors
///
/// The reader's [`ImportError`](ew_interop_api::ImportError) for bytes that are not a workbook or
/// beyond its limits.
pub fn workbook_dump(bytes: &[u8]) -> Result<String, ew_interop_api::ImportError> {
    use ew_import_catalog::sheet::{read_rows, sheet_names};
    let limits = ew_import_catalog::table_limits();
    let escape = |t: &str| {
        t.replace('\\', "\\\\")
            .replace('\t', "\\t")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    };
    let mut out = String::new();
    for name in sheet_names(bytes, &limits)? {
        out.push('[');
        out.push_str(&name);
        out.push_str("]\n");
        let format = ew_import_catalog::SourceFormat::Xlsx;
        let mut rows: Vec<Vec<String>> = (read_rows(bytes, format, Some(&name), &limits)?.iter())
            .map(|r| r.texts())
            .collect();
        if name != ew_reports::xlsx::EW_SHEET && name != ew_reports::xlsx::BASE_SHEET {
            let width = rows.first().map_or(0, Vec::len);
            for row in &mut rows {
                row.resize(width, String::new());
            }
        }
        for row in &rows {
            let cells: Vec<String> = row.iter().map(|c| escape(c)).collect();
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
    }
    Ok(out)
}

/// The folio labels of the pages of the block `block` names, in page order (`ew export report --format pdf`).
///
/// # Errors
///
/// As [`find_block`]; [`RowsError::NoPages`] for a block without pages.
pub fn report_folios(q: &Q, block: &str) -> Result<Vec<String>, RowsError> {
    let (id, _) = find_block(q, block)?;
    let folios: Vec<String> = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .filter(|e| matches!(e.page, PageRef::Generated { block: b, .. } if b == id))
        .map(|e| e.folio.clone())
        .collect();
    if folios.is_empty() {
        return Err(RowsError::NoPages(block.to_owned()));
    }
    Ok(folios)
}

/// Whether the report block named `block` (ID or first folio) has no rows to list (or no pages).
pub fn report_block_has_no_rows(q: &Q, block: &str) -> bool {
    match find_block(q, block) {
        Ok((id, _)) => rows_of(q, id).rows.is_empty(),
        Err(_) => true,
    }
}

/// Whether the project has at least one row of data for the built-in report kind `kind`.
pub fn kind_has_rows(q: &Q, kind: &str) -> bool {
    if kind == "terminal_diagram" {
        return q.devices().iter().any(|(_, d)| d.aspects.strip.is_some());
    }
    let Some(def) = Registry::builtin().by_name(kind) else {
        return false;
    };
    project_rows(q, &def.kind(), None).is_some_and(|s| !s.rows.is_empty())
}

/// The project's first cover page (`PageType::TitlePage`) ID and whether it already embeds a `profile_tables` block.
pub fn cover_page_info(q: &Q) -> Option<(ew_ids::Uuid, bool)> {
    let order = q.get::<PageOrder>(());
    let cover = order.entries.iter().find_map(|e| match e.page {
        PageRef::Drawn(id)
            if q.pages()
                .get(id)
                .is_some_and(|p| p.kind == ew_schema::PageType::TitlePage) =>
        {
            Some(id)
        }
        _ => None,
    })?;
    let has_table = q.report_blocks().iter().any(|(_, b)| {
        b.embedded.as_ref().is_some_and(|e| e.page == cover)
            && matches!(
                b.source,
                ew_schema::ReportSource::Kind(ew_schema::ReportKind::ProfileTables)
            )
    });
    Some((cover.as_uuid(), has_table))
}

/// Where the project's wire colour and size table (its `profile_tables` block) prints: the folio of the page that
/// embeds it (`true`, the cover) or of the first of its own pages (`false`), of the first such table in page order
/// where the project holds more than one; `None` when the project holds none.
pub fn profile_table_place(q: &Q) -> Option<(String, bool)> {
    let order = q.get::<PageOrder>(());
    q.report_blocks()
        .iter()
        .filter(|(_, b)| {
            matches!(
                b.source,
                ew_schema::ReportSource::Kind(ew_schema::ReportKind::ProfileTables)
            )
        })
        .filter_map(|(id, b)| {
            let at = b
                .embedded
                .as_ref()
                .map_or(PageRef::Generated { block: id, index: 0 }, |e| {
                    PageRef::Drawn(e.page)
                });
            let position = order.entries.iter().position(|e| e.page == at)?;
            Some((position, b.embedded.is_some()))
        })
        .min()
        .map(|(position, cover)| (order.entries[position].folio.clone(), cover))
}

/// The devices the parts list leaves out because they have no part (those EW-CORE-041 names), in natural order of
/// their full tags: what the window counts and selects when it shows the parts list.
pub fn unlisted_devices(q: &Q) -> Vec<Id<Device>> {
    let mut out: Vec<(ew_mltext::NaturalKey, Id<Device>)> = q
        .devices()
        .ids()
        .filter(|d| ew_derive::lacks_part(q, *d))
        .map(|d| {
            let tag = q
                .get::<DeviceTag>(d)
                .as_ref()
                .as_ref()
                .map(|t| t.full.clone())
                .unwrap_or_default();
            (ew_mltext::natural_key(&tag), d)
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, d)| d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_ids::Uuid;
    use ew_reports::{Cell, RowId};

    fn strip(n: u128) -> Id<Device> {
        Id::from_uuid(Uuid::from_u128(n))
    }

    /// A data row of strip `s` with the terminal number `t`.
    fn row(s: u128, t: u32) -> Row {
        Row::data(
            RowId(vec![RowKey::Entity(Uuid::from_u128(s)), RowKey::Index(t)]),
            vec![Cell::Number(i64::from(t))],
        )
    }

    fn set(rows: Vec<Row>) -> RowSet {
        let mut set = RowSet::new(Vec::new());
        set.rows = rows;
        set
    }

    /// Every run of a strip in a block is kept, runs concatenated; a strip a
    /// later block lists again keeps the earlier rows and is a repeat naming the later block.
    #[test]
    fn every_run_of_a_strip_is_kept_and_a_repeat_across_blocks_is_named() {
        let first = set(vec![row(1, 1), row(1, 2), row(2, 1), row(1, 3)]);
        let second = set(vec![row(2, 5), row(3, 1)]);
        let got = gather_strips(&[("910".to_owned(), &first), ("912".to_owned(), &second)]);
        assert_eq!(
            got,
            GatheredStrips {
                strips: vec![
                    (strip(1), "910".to_owned(), vec![row(1, 1), row(1, 2), row(1, 3)]),
                    (strip(2), "910".to_owned(), vec![row(2, 1)]),
                    (strip(3), "912".to_owned(), vec![row(3, 1)]),
                ],
                repeats: vec![(strip(2), "912".to_owned())],
            }
        );
    }

    /// `--strip` takes the full tag exactly, else the one printed tag; two strips printing the tag are refused with
    /// their full tags.
    #[test]
    fn a_printed_tag_two_strips_share_is_refused() {
        let tags = vec![
            ("-X1".to_owned(), "=A+L1-X1".to_owned()),
            ("-X2".to_owned(), "=A+L1-X2".to_owned()),
            ("-X1".to_owned(), "=A+L2-X1".to_owned()),
        ];
        assert_eq!(pick_strip("-X2", &tags), Ok(Some(1)));
        assert_eq!(pick_strip("=A+L2-X1", &tags), Ok(Some(2)));
        assert_eq!(pick_strip("-X9", &tags), Ok(None));
        let e = pick_strip("-X1", &tags).unwrap_err();
        assert_eq!(
            e.to_string(),
            "more than one terminal strip has the tag `-X1` (=A+L1-X1, =A+L2-X1); name it by its full tag"
        );
    }

    /// A block without a folio is named in words in the notices; a block with one by its folio.
    #[test]
    fn a_repeated_strip_is_named_in_words() {
        assert_eq!(
            repeat_notice("-X1031", &block_label(Some(912)), &block_label(Some(910))),
            "-X1031 is also in the block on folio 912; its rows come from the block on folio 910."
        );
        assert_eq!(
            repeat_notice("-X1031", &block_label(None), &block_label(Some(910))),
            "-X1031 is also in a terminal diagram block without a folio; its rows come from the block on folio 910."
        );
    }
}
