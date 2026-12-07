// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pagination of an arranged row set into generated pages (doc 09 §3.2, FR-REP-002, FR-PAG-011,
//! FR-PAG-030): the one rule every list is paged by, the table of contents too.
//!
//! ```text
//! paginate(rows, block, layouts, measure):
//!   for group in rows.groups():                    # one implicit group when the block does not group
//!     NewPage break:  close the page if it has rows; the next page uses the next form of the chain
//!     NewFolio break: close the page; the next folio (previous + 1) restarts the form chain
//!     for row in group:
//!       keep-with-next: a heading needs room for itself, the headings after it and the next data row
//!       if measure(page.rows + up to there) > rows and the page has rows:
//!         close the page; open the next (continuation form)
//!       place(row)
//!   a run's last page under LAST_PAGE_ROWS data rows: the page before ends as many rows earlier, where it keeps as many
//!   no data rows: one page with a note: OnePage(text) → that text, printed; OmitPages → "No rows yet." and what gives
//!     the list its rows, the block's place, not printed
//!   source not derived yet → one placeholder page with the reason as its note
//!   number: first_folio, then SubPage (907.1, 907.2 …) or NextFolio (908, 909 …)
//!   title(page) = block.title with {n}, {count}, {group}
//! ```
//!
//! `measure` gives the list-area rows a page's rows take as the page draws them ([`Measure`]): a row whose text breaks
//! onto three lines takes three, and the heading lines above them (the block's head on its first page, the heading a
//! page repeats) count too. The functions here are pure over their inputs (no `Q`), so the algorithm is tested without
//! a model; the `report_block_pages` query ([`crate::BlockPages`]) feeds them the block's rows, its form chain and the
//! measure of its pages, and the table of contents' pages the page order settles are sliced by the same rule
//! (`ReportEngine::toc_pages`).

use std::ops::Range;

use ew_derive::{GeneratedPage, map_ml};
use ew_ids::{Id, v5};
use ew_mltext::MlText;
use ew_schema::{
    ContinuationPolicy, EmptyPolicy, GroupBreak, ReportBlock, ReportKind, ReportSource, Section,
};

use crate::layout::Layouts;
use crate::rowset::{RowKind, RowSet, RowSetStatus};

/// Continuation numbering (FR-PAG-030).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Continuation {
    /// 907, 907.1, 907.2 … (the default).
    SubPage,
    /// 907, 908, 909 …
    NextFolio,
}

/// What happens at a group change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Break {
    /// Rows continue.
    None,
    /// A new page.
    NewPage,
    /// A new folio.
    NewFolio,
}

/// The block parameters pagination needs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlockSpec {
    /// The block.
    pub block: Id<ReportBlock>,
    /// The section of its pages.
    pub section: Option<Id<Section>>,
    /// The first folio number.
    pub first_folio: u32,
    /// Continuation numbering.
    pub continuation: Continuation,
    /// The page-title format ("Wire List {n}").
    pub title: MlText,
    /// The text of the one page a block without data rows prints; `None` omits the pages, the one page is then the
    /// block's place: it shows `no_rows_note` and does not print.
    pub empty: Option<MlText>,
    /// The note of the block's place: "No rows yet." and what gives the list its rows ([`crate::words::no_rows_note`]).
    pub no_rows_note: MlText,
    /// The group break.
    pub group_break: Break,
    /// The sub-page of the first page: 0 numbers it `first_folio` itself; a legend list starts after its layout page
    /// (`first_folio.k`, doc 09 §3.2).
    pub first_sub: u32,
}

impl BlockSpec {
    /// The pagination parameters of a page-oriented block; `None` for an embedded block or one without a
    /// first folio (the model's rule EW-INV-014 rules the latter out), which have no pages. A value of a
    /// newer format falls back to the default (sub-pages, omit when empty, no break).
    pub fn of_block(id: Id<ReportBlock>, block: &ReportBlock) -> Option<BlockSpec> {
        if block.embedded.is_some() {
            return None;
        }
        // A legend list's folio is its layout page's ([`legend_first_sub`]), which the caller sets.
        let first_folio = block.first_folio.or(block.layout_page.map(|_| 0))?;
        Some(BlockSpec {
            block: id,
            section: block.section,
            first_folio,
            continuation: match block.continuation {
                ContinuationPolicy::NextFolio => Continuation::NextFolio,
                ContinuationPolicy::SubPage | ContinuationPolicy::Unknown(_) => Continuation::SubPage,
            },
            title: block.title.clone(),
            empty: match &block.empty {
                EmptyPolicy::OnePage(text) => Some(text.clone()),
                EmptyPolicy::OmitPages | EmptyPolicy::Unknown(_) => None,
            },
            no_rows_note: crate::words::no_rows_note(match &block.source {
                ReportSource::Kind(kind) => kind.name().unwrap_or_default(),
                ReportSource::SqlQuery(_) => "sql",
                ReportSource::Unknown(_) => "",
            }),
            group_break: match block.group.as_ref().map(|g| &g.break_) {
                Some(GroupBreak::NewPage) => Break::NewPage,
                Some(GroupBreak::NewFolio) => Break::NewFolio,
                Some(GroupBreak::None | GroupBreak::Unknown(_)) | None => Break::None,
            },
            first_sub: 0,
        })
    }
}

/// The first sub-page of a legend list's run of `count` pages after its layout page, printed `layout` (`N` or `N.j`)
/// in a section whose drawn pages print `held` (doc 09 §3.2): the least k from 1 (from j + 1) at which none of `N.k` …
/// `N.(k + count − 1)` is held, so that no drawn page splits the run.
pub fn legend_first_sub(number: u32, layout: &str, held: &[String], count: u32) -> u32 {
    let head = number.to_string();
    let after = layout
        .strip_prefix(&head)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|j| j.parse::<u32>().ok())
        .map_or(1, |j| j.saturating_add(1));
    let taken = |k: u32| held.iter().any(|h| *h == format!("{head}.{k}"));
    (after..=u32::MAX)
        .find(|&k| (0..count.max(1)).all(|i| !taken(k.saturating_add(i))))
        .unwrap_or(after)
}

/// Whether a block is a table of contents (its page count comes from the `page_order` fixpoint).
pub fn is_toc(block: &ReportBlock) -> bool {
    matches!(block.source, ReportSource::Kind(ReportKind::Toc))
}

/// One page before numbering.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Slice {
    /// The rows of the page.
    pub rows: Range<u32>,
    /// The index (in [`RowSet::groups`]) of the page's first group.
    pub group: Option<usize>,
    /// The folio run (0 = the first folio; a `NewFolio` break starts the next).
    pub folio: u32,
    /// The page within its folio run (0 = the folio's first page); also its position in the form chain.
    pub sub: u32,
    /// The note printed instead of rows (an empty block's `OnePage` text or its place's sentence, a not-derived
    /// placeholder).
    pub note: Option<MlText>,
    /// Whether the page prints: false only on an empty block's place.
    pub printed: bool,
}

/// What the rows of a page take: `measure(sub, rows)` is the list-area rows the block's rows `rows` take on the `sub`-th
/// page of a folio run (0 = its first form), the heading lines above them included ([`crate::lines`]: the block's
/// head above its first row, the heading a page repeats above a row under it, [`carried_heading`]). The report engine
/// measures them as the page draws them ([`crate::lines::ListMeasure::page_lines`]); a test may count them.
pub type Measure<'m> = dyn Fn(usize, Range<u32>) -> i64 + 'm;

/// Paginates an arranged row set: [`slice()`], then [`number()`].
pub fn paginate(
    set: &RowSet,
    spec: &BlockSpec,
    layouts: &Layouts,
    measure: &Measure<'_>,
) -> Vec<GeneratedPage> {
    let slices = slice(set, spec, layouts, measure);
    number(&slices, set, spec, layouts)
}

/// The fewest data rows the last page of a run of pages holds where the page before it can give them (doc 09 §3.2).
pub const LAST_PAGE_ROWS: usize = 3;

/// The pages of a row set, before numbering (see the module documentation): the one rule every list is paged by, its
/// rows measured by `measure`. Every layout of the chain holds at least one row ([`Layouts::of_form`]), and a page
/// takes at least one row, so the page count is bounded by the row count.
///
/// **The last page of a run** (the list's last page, or the last before a group that starts a page or a folio of its
/// own) holds at least [`LAST_PAGE_ROWS`] data rows where the page before it in the run can give them and keep as many:
/// that page then ends that many data rows earlier, so a list never ends on a page of one or two rows. The page count
/// stays the same.
pub fn slice(set: &RowSet, spec: &BlockSpec, layouts: &Layouts, measure: &Measure<'_>) -> Vec<Slice> {
    if let RowSetStatus::NotDerived(reason) = &set.status {
        return vec![note_slice(reason.words(), true)];
    }
    if set.data_rows() == 0 {
        // A block always keeps its first page: printed with its `OnePage` text, else as its place.
        return vec![match &spec.empty {
            Some(text) => note_slice(text.clone(), true),
            None => note_slice(spec.no_rows_note.clone(), false),
        }];
    }
    let data = |s: &Slice| {
        set.rows[idx(s.rows.start)..idx(s.rows.end)]
            .iter()
            .filter(|r| r.kind == RowKind::Data)
            .count()
    };
    // The pages whose room is lowered, by page index, and by how many rows.
    let mut short: Vec<(usize, i64)> = Vec::new();
    loop {
        let (slices, ends) = fill(set, spec, layouts, &short, measure);
        // The first short last page of a run whose page before, in the same run, can give it rows and keep as many.
        let found = (1..slices.len()).find_map(|k| {
            let (last, before) = (data(&slices[k]), data(&slices[k - 1]));
            let want = LAST_PAGE_ROWS.checked_sub(last).filter(|w| *w > 0)?;
            (ends[k]
                && !ends[k - 1]
                && before >= LAST_PAGE_ROWS + want
                && !short.iter().any(|(p, _)| *p == k - 1))
            .then_some((k - 1, want))
        });
        let Some((page, want)) = found else {
            return slices;
        };
        short.push((page, i64::try_from(want).unwrap_or(0)));
    }
}

/// The pages of a row set filled in order, each page's room lowered by `short` (by page index), and for each page
/// whether it ends a run (the last page, or the last before a group break).
fn fill(
    set: &RowSet,
    spec: &BlockSpec,
    layouts: &Layouts,
    short: &[(usize, i64)],
    measure: &Measure<'_>,
) -> (Vec<Slice>, Vec<bool>) {
    let n = len_u32(set.rows.len());
    let groups: Vec<(Option<usize>, Range<u32>)> = if set.groups.is_empty() {
        vec![(None, 0..n)]
    } else {
        set.groups
            .iter()
            .enumerate()
            .map(|(i, g)| (Some(i), g.rows.start.min(n)..g.rows.end.min(n)))
            .collect()
    };

    let mut out: Vec<Slice> = Vec::new();
    let mut ends: Vec<bool> = Vec::new();
    let mut page = Open::new(0, 0, groups.first().map_or(0, |g| g.1.start));
    for (gi, (group, range)) in groups.iter().enumerate() {
        if range.is_empty() {
            continue;
        }
        if gi > 0 && page.has_rows() {
            match spec.group_break {
                Break::None => {}
                Break::NewPage => page = page.close_into(&mut out, Next::Page, range.start),
                Break::NewFolio => page = page.close_into(&mut out, Next::Folio, range.start),
            }
            // A page closed by the break ends its run.
            ends.resize(out.len(), true);
        }
        if !page.has_rows() {
            page.rows = range.start..range.start;
        }
        for i in range.clone() {
            // Keep-with-next (doc 09 §3.2): a heading stays with the headings after it and at least one data row.
            let mut keep_end = i + 1;
            if matches!(set.rows[idx(i)].kind, RowKind::GroupHeader | RowKind::Heading) {
                for j in i + 1..range.end {
                    keep_end = j + 1;
                    match set.rows[idx(j)].kind {
                        RowKind::GroupHeader | RowKind::Heading => {}
                        RowKind::Data => break,
                        RowKind::GroupFooter => {
                            keep_end = j;
                            break;
                        }
                    }
                }
            }
            let sub = idx(page.sub);
            let room = short
                .iter()
                .filter(|(p, _)| *p == out.len())
                .fold(layouts.page(sub).rows, |c, (_, s)| c.saturating_sub(*s));
            if page.has_rows() && measure(sub, page.rows.start..keep_end) > room {
                page = page.close_into(&mut out, Next::Page, i);
                ends.resize(out.len(), false);
            }
            page.place(i, *group);
        }
    }
    if page.has_rows() {
        out.push(page.into_slice());
    }
    ends.resize(out.len(), true);
    (out, ends)
}

/// The heading a page that starts at row `start` repeats above it (doc 09 §3.2): the last heading row before `start` in
/// its group, where `start` is no heading itself and stands under it, so that the rows there are read against what the
/// heading names; `None` on a block's first page and on a page that starts with a heading.
pub fn carried_heading(set: &RowSet, start: u32) -> Option<usize> {
    let start = idx(start);
    let row = set.rows.get(start)?;
    if start == 0 || matches!(row.kind, RowKind::Heading | RowKind::GroupHeader) {
        return None;
    }
    let group_start = set
        .groups
        .iter()
        .find(|g| idx(g.rows.start) <= start && start < idx(g.rows.end))
        .map_or(0, |g| idx(g.rows.start));
    (group_start..start)
        .rev()
        .find(|&i| set.rows[i].kind == RowKind::Heading)
}

/// Numbers the slices into generated pages: folio numbers and labels, titles, forms, IDs, page count.
pub fn number(slices: &[Slice], set: &RowSet, spec: &BlockSpec, layouts: &Layouts) -> Vec<GeneratedPage> {
    let count = len_u32(slices.len());
    slices
        .iter()
        .zip(0u32..)
        .map(|(s, k)| {
            let (number, label) = match spec.continuation {
                Continuation::SubPage => {
                    let number = spec.first_folio.saturating_add(s.folio);
                    let sub = s.sub.saturating_add(spec.first_sub);
                    let label = if sub == 0 {
                        number.to_string()
                    } else {
                        format!("{number}.{sub}")
                    };
                    (number, label)
                }
                Continuation::NextFolio => {
                    let number = spec.first_folio.saturating_add(k);
                    (number, number.to_string())
                }
            };
            let group = s.group.and_then(|g| set.groups.get(g)).map(|g| g.text.clone());
            let group_text = group.clone().unwrap_or_default();
            let n = (k + 1).to_string();
            let total = count.to_string();
            let title = map_ml(&spec.title, |t| fill_title(t, &n, &total, &group_text));
            // Every page after the first of a folio run says in its title that the list continues, whatever its first
            // row is: the contents and the page's tab read the title.
            let title = if s.sub > 0 {
                continue_title(&spec.title, title)
            } else {
                title
            };
            GeneratedPage {
                id: v5::report_page_id(spec.block, k),
                block: spec.block,
                index: k,
                section: spec.section,
                number,
                label,
                title,
                rows: s.rows.clone(),
                group,
                form: layouts.page(idx(s.sub)).form,
                page_count: count,
                note: s.note.clone(),
                printed: s.printed,
            }
        })
        .collect()
}

/// The page being filled.
struct Open {
    rows: Range<u32>,
    group: Option<usize>,
    folio: u32,
    sub: u32,
}

impl Open {
    fn new(folio: u32, sub: u32, start: u32) -> Open {
        Open {
            rows: start..start,
            group: None,
            folio,
            sub,
        }
    }

    fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    fn place(&mut self, i: u32, group: Option<usize>) {
        self.rows.end = i + 1;
        if self.group.is_none() {
            self.group = group;
        }
    }

    fn into_slice(self) -> Slice {
        Slice {
            rows: self.rows,
            group: self.group,
            folio: self.folio,
            sub: self.sub,
            note: None,
            printed: true,
        }
    }

    /// Pushes this page (if it has rows) and opens the next one at row `start`.
    fn close_into(self, out: &mut Vec<Slice>, next: Next, start: u32) -> Open {
        let (folio, sub) = match next {
            Next::Page => (self.folio, self.sub + 1),
            Next::Folio => (self.folio + 1, 0),
        };
        if self.has_rows() {
            out.push(self.into_slice());
        }
        Open::new(folio, sub, start)
    }
}

/// Where the next page goes.
#[derive(Clone, Copy)]
enum Next {
    /// The next page of the same folio run (the next form of the chain).
    Page,
    /// The first page of the next folio (the chain restarts).
    Folio,
}

fn note_slice(note: MlText, printed: bool) -> Slice {
    Slice {
        rows: 0..0,
        group: None,
        folio: 0,
        sub: 0,
        note: Some(note),
        printed,
    }
}

/// Fills a page-title format in one pass (doc 09 §2.6): `{{` is a literal `{`, `}}` a literal `}`, `{n}`,
/// `{count}` and `{group}` are replaced by the given values (inserted verbatim, never scanned again), and
/// any other `{...}` or lone brace is copied unchanged.
pub fn fill_title(format: &str, n: &str, count: &str, group: &str) -> String {
    let mut out = String::with_capacity(format.len() + 8);
    let mut rest = format;
    while let Some(pos) = rest.find(['{', '}']) {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        if let Some(r) = tail.strip_prefix("{{") {
            out.push('{');
            rest = r;
        } else if let Some(r) = tail.strip_prefix("}}") {
            out.push('}');
            rest = r;
        } else if let Some(r) = tail.strip_prefix("{n}") {
            out.push_str(n);
            rest = r;
        } else if let Some(r) = tail.strip_prefix("{count}") {
            out.push_str(count);
            rest = r;
        } else if let Some(r) = tail.strip_prefix("{group}") {
            out.push_str(group);
            rest = r;
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Whether `format` contains an unescaped `{n}` or `{count}` placeholder.
fn has_page_placeholder(format: &str) -> bool {
    let mut rest = format;
    while let Some(pos) = rest.find('{') {
        let tail = &rest[pos..];
        if let Some(r) = tail.strip_prefix("{{") {
            rest = r;
        } else if tail.starts_with("{n}") || tail.starts_with("{count}") {
            return true;
        } else {
            rest = &tail[1..];
        }
    }
    false
}

/// Appends `(continued)` / `(vervolg)` to continuation page titles whose format has no `{n}`/`{count}`.
fn continue_title(format: &MlText, filled: MlText) -> MlText {
    if let Some(raw) = format.as_neutral() {
        let text = filled.as_neutral().unwrap_or_default();
        if text.is_empty() || has_page_placeholder(raw) {
            return filled;
        }
        return crate::words::in_languages(&text!("list-heading-continued", text.to_owned()));
    }
    MlText::from_langs(filled.languages().map(|lang| {
        let raw = format.get(lang).unwrap_or_default();
        let text = filled.get(lang).unwrap_or_default();
        let next = if text.is_empty() || has_page_placeholder(raw) {
            text.to_owned()
        } else {
            crate::words::text(&text!("list-heading-continued", text.to_owned()), Some(lang))
        };
        (lang.clone(), next)
    }))
}

fn len_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn idx(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}
