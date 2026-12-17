// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `tables` layer of a generated report page: the house report table.
//!
//! The caller (which holds the tracked read context) fills a [`TableView`] with the **printed** texts of
//! one page's rows: the cell values are typed `Cell`s of `ew-reports` rendered late (doc 09 §3.6), so this
//! module only draws strings. [`lower_table`] is a pure function of the view, the form's page-to-sheet
//! map and the font set.
//!
//! # Geometry
//!
//! The table stands where the frame's list area puts it ([`ListArea`], doc 09 §3.8), in printed (sheet)
//! millimetres, converted to page coordinates with the inverse of the frame form's map ([`SheetMap::unapply`]); on
//! the starter A4 frame that is the house form of the reference drawing: table x 16.31 to 277.27 mm, top edge at
//! 15.01 mm. Header and data rows [`ROW_HEIGHT`] (6.52 mm), header fill [`HEADER_FILL`] (#C0C0C0), grid
//! lines [`LINE_WIDTH`] (0.183 mm), text style `text.normal` (8.88 pt), left aligned and centred on the row's
//! midline, inset by [`CELL_PADDING`]. Column widths split the table width by the columns' weights
//! (the integer rounding of a cumulative share, so the edges are exact and the last edge is the right
//! edge). Where a text or a header of the page would shrink (see "Overflow"), the columns with room to spare give it to
//! the columns that shrink, up to the width their widest text takes at the full size ([`MeasuredTable::edges`]); a text
//! that still does not fit at the smallest size breaks onto further lines ([`MeasuredTable::page`]), by the one measure
//! the pagination counts the page's rows with ([`MeasuredTable`]).
//!
//! A caption ([`TableView::caption`]) stands in its own row above the header in style [`CAPTION_STYLE`], a legend
//! ([`TableView::legend`]) in a row directly under the last row drawn, in the rows' style; both left aligned, without
//! lines, shrunk, cut and reported as a cell is.
//!
//! # Paint order
//!
//! The header fill; then the grid, each line once: the outline, the row separators and the column
//! separators (a heading row, which spans every column, has none); then the caption, the header texts, the row
//! texts in row order and the legend. Only the rows given are drawn: the table ends below the last row, as on the
//! reference.
//!
//! # Overflow
//!
//! Text that does not fit its cell shrinks to a printed cap height of [`MIN_CAP_HEIGHT`]; still too wide, it is cut
//! with an ellipsis at that size (doc 09 §7 item 5) and reported ([`TableFinding::Overflow`], carried by
//! [`PageFinding::Table`](crate::page::PageFinding::Table)). A cell never prints over its neighbour, and never
//! silently (FR-REP-039). A note across the table ([`MeasuredRowInput::note`]) does not shrink: too wide, it wraps.
//!
//! # Row links
//!
//! A [`TableLink`] of a data cell without a span carries a [`Link::Source`] to its destination on the cell's text,
//! which the PDF writes as a link annotation over the text (FR-REP-042). A link with a span (one listed item of the
//! cell, the "101" of "101, 103") is drawn as a cross-reference text's item link is (ADR-0015 amendment 9): one
//! invisible path over the box of that span's glyphs, after the cell's text items, carrying the link; the text
//! items then carry none. Not drawn yet: group header and footer templates (a group row prints as a heading row).

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use ew_dl::{Brush, Color, Destination, Item, Link, Path, Stroke};
use ew_schema::{ListArea, Overflow, ShrinkSpec};
use ew_text::{DEFAULT_STYLE_KEY, FontSet, TextStyle, TextStyleTable};
use ew_units::{Nm, Pt2, Rect};

use crate::forms::{BoxSpec, CELL_PADDING, OverflowKind, SheetMap, lay_out, min_size};
use crate::page::span_quads;

/// The height of the header and of every row, printed.
pub const ROW_HEIGHT: Nm = ew_schema::HOUSE_ROW_HEIGHT;
/// The grid line width, printed.
pub const LINE_WIDTH: Nm = Nm(183_000);
/// The header fill.
pub const HEADER_FILL: Color = Color::from_rgb8(192, 192, 192);
/// The style of a caption: the title style of the embedded boxes.
pub const CAPTION_STYLE: &str = crate::embedded::BOX_TITLE_STYLE;
/// The smallest printed cap height of shrink-to-fit (doc 09 §2.5; the 1.8 mm of REF-088).
pub const MIN_CAP_HEIGHT: Nm = Nm(1_800_000);

/// One column of the table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableColumn {
    /// The printed header.
    pub header: String,
    /// The relative width; a column with weight 0 takes no width (and draws nothing).
    pub weight: u32,
}

/// The kind of a printed row.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TableRowKind {
    /// A data row: one text per column.
    #[default]
    Data,
    /// A wrapped continuation line of a [`TableRowKind::Data`] row: drawn without a separator rule above it.
    Continuation,
    /// A heading (also a group header or footer): the first text spans every column.
    Heading,
    /// A wrapped continuation line of a [`TableRowKind::Heading`] row: spans every column without a separator rule
    /// above it.
    HeadingContinuation,
}

impl TableRowKind {
    /// Whether this row continues the logical row above it without a horizontal separator rule.
    pub fn is_continuation(self) -> bool {
        matches!(
            self,
            TableRowKind::Continuation | TableRowKind::HeadingContinuation
        )
    }

    /// Whether this row spans every column (`Heading` or `HeadingContinuation`).
    pub fn is_heading(self) -> bool {
        matches!(self, TableRowKind::Heading | TableRowKind::HeadingContinuation)
    }
}

/// One printed row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableRow {
    /// The kind.
    pub kind: TableRowKind,
    /// One text per column (a heading row uses the first).
    pub cells: Vec<String>,
    /// The links of the row's cells (FR-REP-042).
    pub links: Vec<TableLink>,
}

/// One link of a table cell (FR-REP-042).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableLink {
    /// The column of the cell.
    pub column: usize,
    /// The byte span of the linked item in the cell's text, or `None` for the whole text.
    pub span: Option<Range<usize>>,
    /// Where the link goes.
    pub dest: Destination,
    /// The cell is where links to `dest` land ([`Link::Target`]: a legend row its device's label links to, doc 12
    /// §5.4), not a link itself.
    pub target: bool,
}

impl TableLink {
    /// A link over the whole text of the cell in `column`.
    pub fn whole(column: usize, dest: Destination) -> TableLink {
        TableLink {
            column,
            span: None,
            dest,
            target: false,
        }
    }
}

/// The table of one generated page.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TableView {
    /// The columns.
    pub columns: Vec<TableColumn>,
    /// The rows of the page, in order.
    pub rows: Vec<TableRow>,
    /// A text printed in one row spanning every column instead of `rows` (the placeholder of a row
    /// source that is not derived yet, or an empty block's text).
    pub note: Option<String>,
    /// The line above the header (the block's caption), `None` for none; drawn where the list area has a caption row.
    pub caption: Option<String>,
    /// The line under the last row drawn (the block's legend), `None` for none.
    pub legend: Option<String>,
    /// The page's column edges in sheet coordinates (`columns.len() + 1`), as [`MeasuredTable::page`] broke the rows by them;
    /// `None` lets [`lower_table`] take them from [`MeasuredTable::edges`] of the rows given.
    pub edges: Option<Vec<Nm>>,
}

/// What lowering a table found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableFinding {
    /// A text does not fit its cell cleanly (FR-REP-039).
    Overflow {
        /// The row (0-based, in `rows`; `None` for the header or the note).
        row: Option<usize>,
        /// The column.
        column: usize,
        /// The full text.
        text: String,
        /// What happened.
        kind: OverflowKind,
    },
    /// More rows than the page's list area holds ([`ListArea::rows`]): the first `drawn` are drawn.
    TooManyRows {
        /// The rows given.
        given: usize,
        /// The rows drawn.
        drawn: usize,
    },
    /// Characters without a glyph in the font set (FR-OUT-027).
    MissingGlyphs {
        /// The text.
        text: String,
        /// The characters, each once.
        chars: Vec<char>,
    },
}

/// The lowered table: items in page coordinates and what to report.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LoweredTable {
    /// The items in paint order.
    pub items: Vec<Item>,
    /// The findings in paint order.
    pub findings: Vec<TableFinding>,
}

/// The column edges of a table spanning `left` to `right`: `columns.len() + 1` values split by weight, each edge the
/// integer rounding of its cumulative share, the last exactly `right` (the house rule, shared with the embedded tables
/// of [`crate::embedded`]).
pub fn column_edges_in(columns: &[TableColumn], left: Nm, right: Nm) -> Vec<Nm> {
    let total: i128 = columns.iter().map(|c| i128::from(c.weight)).sum();
    let width = i128::from(right.0 - left.0);
    let mut edges = Vec::with_capacity(columns.len() + 1);
    edges.push(left);
    let mut acc: i128 = 0;
    for c in columns {
        acc += i128::from(c.weight);
        let x = if total == 0 { 0 } else { width * acc / total };
        edges.push(Nm(left.0 + i64::try_from(x).unwrap_or(0)));
    }
    if let Some(last) = edges.last_mut()
        && total > 0
    {
        *last = right;
    }
    edges
}

/// The house cell rule (shared with [`crate::embedded`]): `s` left aligned in `rect` (page coordinates), centred on its
/// midline and inset by [`CELL_PADDING`], shrunk to the printed cap height [`MIN_CAP_HEIGHT`] when it does not fit, then
/// cut with an ellipsis at that size and reported ([`TableFinding::Overflow`] at `at`,
/// `(row, column)`; a cut text carries no span links); characters without a glyph are
/// reported too. An empty text draws nothing. `links` are the cell's links: the first without a span is set on every
/// item of the text; each with a span adds an invisible path over that span's glyphs ([`span_quads`]) carrying it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_cell(
    out: &mut LoweredTable,
    fonts: &FontSet,
    style: &TextStyle,
    sheet: SheetMap,
    rect: Rect,
    s: &str,
    at: (Option<usize>, usize),
    links: &[&TableLink],
) {
    if s.is_empty() {
        return;
    }
    let shrink = Overflow::ShrinkToFit(ShrinkSpec {
        min_cap_height: MIN_CAP_HEIGHT,
        extra: Default::default(),
    });
    let ellipsis = Overflow::Ellipsis;
    let spec = |overflow| BoxSpec {
        rect,
        halign: -1,
        valign: 0,
        padding: CELL_PADDING,
        overflow: Some(overflow),
        max_lines: 1,
        sheet,
        pixel: None,
    };
    let mut laid = lay_out(fonts, s, style, &spec(&shrink));
    // Still too wide at the smallest size: cut with an ellipsis at that size (doc 09 §7 item 5), so that a cell never
    // prints over its neighbour. Two lines are no way out: at the smallest size their pitch exceeds the row.
    let cut = laid.overflow == Some(OverflowKind::ShrinkLimit);
    if cut {
        let floor = style.with_size(laid.shaped.run.size);
        laid = lay_out(fonts, s, &floor, &spec(&ellipsis));
    }
    if !laid.shaped.missing.is_empty() {
        out.findings.push(TableFinding::MissingGlyphs {
            text: s.to_owned(),
            chars: laid.shaped.missing.clone(),
        });
    }
    if let Some(kind) = laid.overflow {
        out.findings.push(TableFinding::Overflow {
            row: at.0,
            column: at.1,
            text: s.to_owned(),
            kind,
        });
    }
    // The style at the size the text was laid out in (shrink-to-fit may have made it smaller).
    let final_style = style.with_size(laid.shaped.run.size);
    // One call for all the cell's spans: the boxes come from the drawn shaping, which `span_quads` cannot redo (it takes
    // no fonts).
    // A cut text has no boxes for the spans of the whole one.
    let spanned: Vec<(&Range<usize>, Destination)> = links
        .iter()
        .filter(|_| !cut)
        .filter_map(|l| Some((l.span.as_ref()?, l.dest)))
        .collect();
    let ranges: Vec<&Range<usize>> = spanned.iter().map(|(r, _)| *r).collect();
    let carriers: Vec<Item> = span_quads(
        fonts.vertical_metrics(&final_style),
        s,
        &laid.shaped,
        &laid.items,
        &ranges,
    )
    .into_iter()
    .zip(&spanned)
    .filter_map(|(quad, (_, dest))| {
        Some(Item::path(Path::polygon(&quad?), None, None).with_link(Link::Source(*dest)))
    })
    .collect();
    match links.iter().find(|l| l.span.is_none()) {
        Some(l) => {
            let link = if l.target {
                Link::Target(l.dest)
            } else {
                Link::Source(l.dest)
            };
            out.items
                .extend(laid.items.into_iter().map(|i| i.with_link(link)));
        }
        None => out.items.extend(laid.items),
    }
    out.items.extend(carriers);
}

/// The horizontal space in page coordinates available inside a cell spanning sheet edges `left..right`.
fn avail_page_width(left: Nm, right: Nm, sheet: SheetMap) -> i64 {
    let x0 = sheet.unapply(Pt2::new(left, Nm(0))).x.0;
    let x1 = sheet.unapply(Pt2::new(right, Nm(0))).x.0;
    (x1 - x0 - 2 * CELL_PADDING.0).max(0)
}

/// Moves column boundaries from `lacking` and `spare` widths without changing `edges[0]` or `edges[n]`.
pub(crate) fn redistribute_widths(mut edges: Vec<Nm>, lacking: &[i64], spare: &[i64]) -> Vec<Nm> {
    let n = lacking.len();
    let lack: i64 = lacking.iter().sum();
    let room: i64 = spare.iter().sum();
    let moved = lack.min(room);
    if moved == 0 {
        return edges;
    }
    let share = |part: i64, whole: i64| {
        i64::try_from(i128::from(moved) * i128::from(part) / i128::from(whole)).unwrap_or(0)
    };
    let mut out = Vec::with_capacity(n + 1);
    out.push(edges[0]);
    for c in 0..n {
        let w = edges[c + 1].0 - edges[c].0;
        let grow = if lacking[c] > 0 {
            share(lacking[c], lack)
        } else {
            0
        };
        let give = if spare[c] > 0 { share(spare[c], room) } else { 0 };
        let last = *out.last().unwrap_or(&edges[0]);
        out.push(Nm(last.0 + w + grow - give));
    }
    // The rounding's remainder stays in the last column: the right edge is the table's.
    if let Some(last) = out.last_mut() {
        *last = edges.pop().unwrap_or(edges[0]);
    }
    out
}

/// The column edges widened from precomputed column widths at full size (`need`), smallest size (`need_floor`),
/// header smallest size (`header_floor`), whether a text or the header of the column would shrink at its weight's width
/// (`shrinks`), and whether one would be cut there (`cuts`, a column that also shrinks): [`MeasuredTable::edges`].
fn widened_from_needs(
    columns: &[TableColumn],
    mut edges: Vec<Nm>,
    need: &[i64],
    need_floor: &[i64],
    header_floor: &[i64],
    shrinks: &[bool],
    cuts: &[bool],
) -> Vec<Nm> {
    let n = columns.len();
    // Headers never wrap: satisfy every weighted column's header floor first, before wrapping body columns draw down
    // the room.
    let h_lacking: Vec<i64> = (0..n)
        .map(|c| {
            if columns[c].weight > 0 {
                (header_floor[c] - (edges[c + 1].0 - edges[c].0)).max(0)
            } else {
                0
            }
        })
        .collect();
    let h_lack: i64 = h_lacking.iter().sum();
    if h_lack > 0 {
        let non_cut_spare = |floors: &[i64]| -> Vec<i64> {
            (0..n)
                .map(|c| {
                    if columns[c].weight > 0 && !cuts[c] && h_lacking[c] == 0 {
                        (edges[c + 1].0 - edges[c].0 - floors[c].max(header_floor[c])).max(0)
                    } else {
                        0
                    }
                })
                .collect()
        };
        let mut h_spare = non_cut_spare(need);
        if h_spare.iter().sum::<i64>() < h_lack {
            h_spare = non_cut_spare(need_floor);
        }
        if h_spare.iter().sum::<i64>() < h_lack {
            h_spare = (0..n)
                .map(|c| {
                    if columns[c].weight > 0 && h_lacking[c] == 0 {
                        (edges[c + 1].0 - edges[c].0 - header_floor[c]).max(0)
                    } else {
                        0
                    }
                })
                .collect();
        }
        edges = redistribute_widths(edges, &h_lacking, &h_spare);
    }

    let width = |c: usize| edges[c + 1].0 - edges[c].0;
    let lacking_at = |target: &[i64], of: &[bool]| -> Vec<i64> {
        (0..n)
            .map(|c| if of[c] { (target[c] - width(c)).max(0) } else { 0 })
            .collect()
    };
    let spare_at = |target: &[i64], of: &[bool]| -> Vec<i64> {
        (0..n)
            .map(|c| {
                if columns[c].weight > 0 && !of[c] {
                    (width(c) - target[c].max(header_floor[c])).max(0)
                } else {
                    0
                }
            })
            .collect()
    };
    // A column takes the width its texts and its header need at the full size before any of them shrinks, from the
    // room the others spare at that size; where that room is not enough, it is shared in proportion to what each lacks.
    let lacking = lacking_at(need, shrinks);
    let lack: i64 = lacking.iter().sum();
    if lack == 0 {
        return edges;
    }
    let spare = spare_at(need, shrinks);
    if !cuts.contains(&true) || spare.iter().sum::<i64>() >= lack {
        return redistribute_widths(edges, &lacking, &spare);
    }
    // A text would be cut and the room is not enough for every column: the columns that cut take it first, what they
    // lack at the full size; where the others' room at that size is not enough either (a table of many columns, whose
    // texts print smaller than the full size), what they lack at the smallest size from the room the others spare at
    // that size: no text is cut while the columns hold them all at that size.
    let (mut lacking, mut spare) = (lacking_at(need, cuts), spare_at(need, cuts));
    if spare.iter().sum::<i64>() < lacking.iter().sum::<i64>() {
        lacking = lacking_at(need_floor, cuts);
        spare = spare_at(need_floor, cuts);
    }
    redistribute_widths(edges, &lacking, &spare)
}

/// Whether a cell's text may break onto its next line at the space at byte `at` of `s`: the one rule of where a list's
/// cell breaks (doc 09 §3.2). A cell breaks at a space only, and not at a space beside "…" (a range "-201U3-Q1 …
/// -202U2-Q4" stays whole) nor at one between a number and its unit (a digit before it and a word of at most three
/// characters after it: "2.5 mm²", "16 A", "3 pc"). So a tag ("-X1031:U"), a part number ("3RT2015-1BB40") and a number
/// with its unit are never broken inside while a space offers; a word wider than the cell alone is broken between its
/// characters ([`break_lines`]).
fn breaks_at(s: &str, at: usize) -> bool {
    let (before, after) = (&s[..at], &s[at + 1..]);
    if before.ends_with('…') || after.starts_with('…') {
        return false;
    }
    let word = after.split(' ').next().unwrap_or("");
    let unit = before.ends_with(|c: char| c.is_ascii_digit())
        && !word.is_empty()
        && word.chars().count() <= 3
        && !word.starts_with(|c: char| c.is_ascii_digit());
    !unit
}

/// The lines `s` prints on in a cell whose text is `avail` wide (page coordinates), where it does not fit on one line at
/// the smallest size (`floor_adv`, its advance at `floor`, is wider than `avail`): as many words on a line at the full
/// size `style` as fit, words parted only where [`breaks_at`] allows; a word that fits only at a smaller size stands on
/// a line of its own (the cell shrinks it), and one wider than the cell at `floor` is broken between its characters. One
/// line where the text fits, and where the cell has no room.
fn break_lines(
    s: &str,
    fonts: &FontSet,
    style: &TextStyle,
    floor: &TextStyle,
    avail: i64,
    floor_adv: i64,
) -> Vec<Range<usize>> {
    if s.is_empty() || avail <= 0 || floor_adv <= avail {
        return std::iter::once(0..s.len()).collect();
    }
    let fits = |r: &Range<usize>, st: &TextStyle| fonts.shape(&s[r.clone()], st, None).advance().0 <= avail;
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        if ch == ' ' && breaks_at(s, i) {
            if i > start {
                words.push(start..i);
            }
            start = i + 1;
        }
    }
    if start < s.len() {
        words.push(start..s.len());
    }
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut line: Option<Range<usize>> = None;
    for word in words {
        if let Some(l) = line.take() {
            let joined = l.start..word.end;
            if fits(&joined, style) {
                line = Some(joined);
                continue;
            }
            out.push(l);
        }
        if fits(&word, floor) {
            line = Some(word);
            continue;
        }
        // A word wider than the cell at the smallest size: as many characters on a line as fit at that size.
        let mut pos = word.start;
        while pos < word.end {
            let mut ends: Vec<usize> = s[pos..word.end]
                .char_indices()
                .skip(1)
                .map(|(off, _)| pos + off)
                .collect();
            ends.push(word.end);
            let (mut lo, mut hi) = (0usize, ends.len());
            while lo + 1 < hi {
                let mid = (lo + hi) / 2;
                if fits(&(pos..ends[mid]), floor) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push(pos..ends[lo]);
            pos = ends[lo];
        }
    }
    out.extend(line);
    if out.is_empty() {
        out.push(0..s.len());
    }
    out
}

/// Remaps `links` belonging to column `col` of `full_text` onto line `line_idx` (`lines[line_idx]`).
fn remap_links(
    links: &[&TableLink],
    col: usize,
    full_text: &str,
    lines: &[Range<usize>],
    line_idx: usize,
) -> Vec<TableLink> {
    let range = &lines[line_idx];
    if full_text[range.clone()].is_empty() {
        return Vec::new();
    }
    links
        .iter()
        .filter_map(|l| {
            if l.target && line_idx > 0 {
                return None;
            }
            match &l.span {
                None => Some(TableLink {
                    column: col,
                    span: None,
                    dest: l.dest,
                    target: l.target,
                }),
                Some(span) => {
                    let lo = span.start.max(range.start);
                    let hi = span.end.min(range.end);
                    // Lazily: a span wholly before the line has `hi` before the line's start.
                    (lo < hi).then(|| TableLink {
                        column: col,
                        span: Some((lo - range.start)..(hi - range.start)),
                        dest: l.dest,
                        target: l.target,
                    })
                }
            }
        })
        .collect()
}

/// One row of a list given to [`MeasuredTable`]: the lines it prints before any break (two on a page that prints each
/// end of a wire on a line of its own), each its kind and one text per column (a heading only its first).
#[derive(Clone, Debug)]
pub struct MeasuredRowInput {
    /// Its printed lines before any break.
    pub sub_rows: Vec<(TableRowKind, Vec<String>)>,
    /// Whether it is a note across the table (a footer under the list, doc 09 §7 item 5): its text wraps at the full
    /// size and never shrinks, so that the notes of a list print at one size; a heading shrinks before it wraps.
    pub note: bool,
}

/// One text of a [`MeasuredTable`], held once however many cells print it: an upper bound of its advance in font units
/// ([`FontSet::advance_bounds`]; `None` where it has none), and its advance in font units, shaped once the first time a bound does not settle a question (a text that fits by its bound is never
/// shaped); every size's advance follows from it ([`ew_text::units_to_nm`], as [`FontSet::shape`] gives it).
#[derive(Debug)]
struct MeasuredCell {
    text: String,
    bound: Option<i64>,
    /// Its advance in font units, and at the full and the smallest size of the table's sheet.
    shaped: OnceLock<(i64, i64, i64)>,
}

impl PartialEq for MeasuredCell {
    /// The text decides; the bounds and the advances follow from it.
    fn eq(&self, other: &MeasuredCell) -> bool {
        self.text == other.text
    }
}

impl Eq for MeasuredCell {}

#[derive(Debug, PartialEq, Eq)]
struct MeasuredSubRow {
    kind: TableRowKind,
    cells: Vec<Arc<MeasuredCell>>,
}

#[derive(Debug, PartialEq, Eq)]
struct MeasuredRow {
    sub_rows: Vec<MeasuredSubRow>,
    note: bool,
}

/// The lines of each cell of a printed line, by column ([`break_lines`]).
type LineCells = Vec<Vec<Range<usize>>>;

/// The rows of a [`MeasuredTable`] at the weights' edges of one page geometry ([`MeasuredTable::base`]).
#[derive(Debug)]
struct BaseLines {
    area: ListArea,
    sheet: SheetMap,
    /// Whether a header lacks room or is cut there.
    headers: bool,
    /// Each row: whether a text of it is cut there, and its lines there (0 for a row with a cut text).
    rows: Vec<(bool, usize)>,
}

/// The one measure of a list's rows (doc 09 §3.2): the pagination asks it how many list-area rows the rows of a page
/// take ([`MeasuredTable::lines`], [`MeasuredTable::lead_lines`]), and the page asks it where they break when it is
/// drawn ([`MeasuredTable::page`]), both through one function, so a page draws the lines its pagination counted. A
/// text is shaped only where its upper bound ([`FontSet::advance_bounds`]) does not show that it fits, and then once,
/// at the full size and at the smallest of `sheet`; a page on another frame shapes it again at its own.
#[derive(Debug)]
pub struct MeasuredTable<'f> {
    columns: Vec<TableColumn>,
    fonts: &'f FontSet,
    style: TextStyle,
    floor: TextStyle,
    upem: u16,
    sheet: SheetMap,
    headers: Vec<Arc<MeasuredCell>>,
    rows: Vec<MeasuredRow>,
    leads: Vec<Arc<MeasuredCell>>,
    /// The rows at the weights' edges, per page geometry asked.
    base: Mutex<Vec<Arc<BaseLines>>>,
}

impl PartialEq for MeasuredTable<'_> {
    fn eq(&self, other: &MeasuredTable<'_>) -> bool {
        std::ptr::eq(self.fonts, other.fonts)
            && self.columns == other.columns
            && self.style == other.style
            && self.floor == other.floor
            && self.sheet == other.sheet
            && self.rows == other.rows
            && self.leads == other.leads
    }
}

impl Eq for MeasuredTable<'_> {}

impl<'f> MeasuredTable<'f> {
    /// The measure of the headers of `columns`, the texts of `rows` and the heading texts `leads` (the lines a page may
    /// print above its rows) in the default style of `styles`, at the full size and at the smallest size on `sheet`.
    pub fn new(
        columns: Vec<TableColumn>,
        rows: Vec<MeasuredRowInput>,
        leads: Vec<String>,
        sheet: SheetMap,
        fonts: &'f FontSet,
        styles: &TextStyleTable,
    ) -> Self {
        let style = styles.resolve_or_default(DEFAULT_STYLE_KEY);
        let floor = style.with_size(min_size(fonts, &style, MIN_CAP_HEIGHT, sheet).min(style.size));
        // Each text once: a cell that prints a text another cell prints shares its measure.
        let mut held: BTreeMap<String, Arc<MeasuredCell>> = BTreeMap::new();
        let mut bounds = fonts.advance_bounds(&style);
        let upem = bounds.units_per_em();
        let mut cell = |text: String| {
            Arc::clone(held.entry(text).or_insert_with_key(|text| {
                Arc::new(MeasuredCell {
                    bound: bounds.units(text),
                    text: text.clone(),
                    shaped: OnceLock::new(),
                })
            }))
        };
        let headers = columns.iter().map(|c| cell(c.header.clone())).collect();
        let mut measured = Vec::with_capacity(rows.len());
        for r in rows {
            let mut sub_rows = Vec::with_capacity(r.sub_rows.len());
            for (kind, cells) in r.sub_rows {
                let cells = cells.into_iter().map(&mut cell).collect();
                sub_rows.push(MeasuredSubRow { kind, cells });
            }
            measured.push(MeasuredRow {
                sub_rows,
                note: r.note,
            });
        }
        let rows = measured;
        let leads = leads.into_iter().map(&mut cell).collect();
        Self {
            columns,
            fonts,
            style,
            floor,
            upem,
            sheet,
            headers,
            rows,
            leads,
            base: Mutex::new(Vec::new()),
        }
    }

    /// The columns.
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// The smallest size on `sheet`.
    fn floor_for(&self, sheet: SheetMap) -> TextStyle {
        if sheet == self.sheet {
            self.floor
        } else {
            self.style
                .with_size(min_size(self.fonts, &self.style, MIN_CAP_HEIGHT, sheet).min(self.style.size))
        }
    }

    /// The shaped advances of `cell` at the full size and at the smallest size of the table's sheet.
    fn shaped(&self, cell: &MeasuredCell) -> (i64, i64) {
        if cell.text.is_empty() {
            return (0, 0);
        }
        let (_, full, small) = self.units(cell);
        (full, small)
    }

    /// The advance of `cell` in font units, and at the full and the smallest size of the table's sheet: shaped once at
    /// an em of as many nanometres as the face has units, where [`FontSet::shape`] gives the units themselves.
    fn units(&self, cell: &MeasuredCell) -> (i64, i64, i64) {
        *cell.shaped.get_or_init(|| {
            let em = self.style.with_size(Nm(i64::from(self.upem)));
            let units = self.fonts.shape(&cell.text, &em, None).advance().0;
            (
                units,
                self.scaled(units, self.style.size),
                self.scaled(units, self.floor.size),
            )
        })
    }

    /// `units` font units at the size `size`, as [`FontSet::shape`] converts them ([`ew_text::units_to_nm`]).
    fn scaled(&self, units: i64, size: Nm) -> i64 {
        // Whole font units below 2^24 are exact in an `f32`.
        #[allow(clippy::cast_precision_loss)]
        ew_text::units_to_nm(units as f32, size.0.max(0), self.upem)
    }

    /// The advance of `cell` at the size `size` of the table's style ([`MeasuredTable::units`]).
    fn advance(&self, cell: &MeasuredCell, size: Nm) -> i64 {
        if cell.text.is_empty() {
            return 0;
        }
        let (units, full, small) = self.units(cell);
        if size == self.style.size {
            full
        } else if size == self.floor.size {
            small
        } else {
            self.scaled(units, size)
        }
    }

    /// The upper bound of `cell`'s advance at the size `size` of the table's style (`i64::MAX` where it has none).
    fn bound(&self, cell: &MeasuredCell, size: Nm) -> i64 {
        cell.bound.map_or(i64::MAX, |units| self.scaled(units, size))
    }

    /// Whether `cell` fits `avail` (page coordinates) on one line at the size of `style` (the full size, or the smallest
    /// on a sheet): by its bound where that settles it, else shaped.
    fn fits(&self, cell: &MeasuredCell, style: &TextStyle, avail: i64) -> bool {
        self.bound(cell, style.size) <= avail || self.advance(cell, style.size) <= avail
    }

    /// The widest of `cells` by `exact` (`None` for no cell): the cell of the greatest upper bound `bound` shaped
    /// first, then only the cells whose bound passes the widest found.
    fn widest<'c>(
        cells: impl Iterator<Item = &'c MeasuredCell> + Clone,
        bound: impl Fn(&MeasuredCell) -> i64,
        exact: impl Fn(&MeasuredCell) -> i64,
    ) -> Option<i64> {
        let first = cells.clone().max_by_key(|c| bound(c))?;
        let mut widest = exact(first);
        for cell in cells {
            if bound(cell) > widest {
                widest = widest.max(exact(cell));
            }
        }
        Some(widest)
    }

    /// The column edges of a page that prints the rows `range` on `area` (sheet coordinates): the weights' edges, where
    /// a header or a text of those rows would shrink the columns with room to spare give some of it to those that lack
    /// it ([`widened_from_needs`]).
    pub fn edges(&self, range: Range<usize>, area: &ListArea, sheet: SheetMap) -> Vec<Nm> {
        let n = self.columns.len();
        let base_edges = column_edges_in(&self.columns, area.left, area.right);
        if n < 2 {
            return base_edges;
        }
        let rows = &self.rows[range.start.min(self.rows.len())..range.end.min(self.rows.len())];
        let floor = self.floor_for(sheet);
        let pad = 2 * CELL_PADDING.0;
        // Scaled to sheet coordinates, plus 64 nm of rounding headroom so that `unapply(edges)` never falls a
        // nanometre short of the advance and its padding.
        let width = |adv: i64| sheet.scale_len(Nm(adv + pad)).0 + 64;
        let texts = |c: usize| {
            rows.iter()
                .flat_map(|r| &r.sub_rows)
                .filter(|sub| !sub.kind.is_heading())
                .filter_map(move |sub| sub.cells.get(c))
                .map(|cell| &**cell)
                .filter(|cell| !cell.text.is_empty())
        };
        let mut cuts = vec![false; n];
        let mut shrinks = vec![false; n];
        let mut header_lacks = false;
        for (c, col) in self.columns.iter().enumerate() {
            if col.weight == 0 {
                continue;
            }
            let avail_base = avail_page_width(base_edges[c], base_edges[c + 1], sheet);
            if !col.header.is_empty() {
                let header = &self.headers[c];
                let base_width = base_edges[c + 1].0 - base_edges[c].0;
                let bound = self.bound(header, floor.size);
                let settled = avail_base > 0 && bound <= avail_base && width(bound) <= base_width;
                if !settled {
                    let h_floor = self.advance(header, floor.size);
                    header_lacks |= width(h_floor) > base_width;
                    cuts[c] |= avail_base <= 0 || h_floor > avail_base;
                }
                shrinks[c] |= !self.fits(header, &self.style, avail_base);
            }
            cuts[c] |= texts(c).any(|cell| avail_base <= 0 || !self.fits(cell, &floor, avail_base));
            shrinks[c] |= cuts[c] || texts(c).any(|cell| !self.fits(cell, &self.style, avail_base));
        }
        // Without a text or a header that shrinks, the edges stay the weights' (as `widened_from_needs` leaves them):
        // no widest text is asked for.
        if !header_lacks && !shrinks.contains(&true) {
            return base_edges;
        }
        let mut need = vec![0i64; n];
        let mut need_floor = vec![0i64; n];
        let mut header_floor = vec![0i64; n];
        for (c, col) in self.columns.iter().enumerate() {
            if col.weight == 0 {
                continue;
            }
            let header = if col.header.is_empty() {
                0
            } else {
                header_floor[c] = width(self.advance(&self.headers[c], floor.size));
                width(self.shaped(&self.headers[c]).0)
            };
            let full = Self::widest(
                texts(c),
                |cell| self.bound(cell, self.style.size),
                |cell| self.shaped(cell).0,
            );
            let small = Self::widest(
                texts(c),
                |cell| self.bound(cell, floor.size),
                |cell| self.advance(cell, floor.size),
            );
            need[c] = header.max(full.map_or(0, width));
            need_floor[c] = header_floor[c].max(small.map_or(0, width));
        }
        widened_from_needs(
            &self.columns,
            base_edges,
            &need,
            &need_floor,
            &header_floor,
            &shrinks,
            &cuts,
        )
    }

    /// The lines ([`break_lines`]) of `cell` in `avail` at `floor`, the smallest size on `sheet`: one where it fits.
    fn breaks(&self, cell: &MeasuredCell, floor: &TextStyle, avail: i64) -> Vec<Range<usize>> {
        if avail <= 0 || self.bound(cell, floor.size) <= avail {
            return std::iter::once(0..cell.text.len()).collect();
        }
        let floor_adv = self.advance(cell, floor.size);
        break_lines(&cell.text, self.fonts, &self.style, floor, avail, floor_adv)
    }

    /// The lines of a heading's `cell` of `row` across the table, `across` wide: a note's broken at the full size, so
    /// that none of its lines shrinks ([`MeasuredRowInput::note`]), a heading's at `floor` as any cell's.
    fn across(
        &self,
        row: &MeasuredRow,
        cell: &MeasuredCell,
        floor: &TextStyle,
        across: i64,
    ) -> Vec<Range<usize>> {
        self.breaks(cell, if row.note { &self.style } else { floor }, across)
    }

    /// The column edges of a page that prints the rows `range` on `area` ([`MeasuredTable::edges`]) and, for each
    /// printed line of those rows in order, the lines ([`break_lines`]) of each of its cells: a heading's text across the
    /// table, a data line's cells in their columns (a cell of a column without width on one line).
    fn laid(&self, range: Range<usize>, area: &ListArea, sheet: SheetMap) -> (Vec<Nm>, Vec<LineCells>) {
        let edges = self.edges(range.clone(), area, sheet);
        let floor = self.floor_for(sheet);
        let avail: Vec<i64> = (0..self.columns.len())
            .map(|c| avail_page_width(edges[c], edges[c + 1], sheet))
            .collect();
        let across = avail_page_width(area.left, area.right, sheet);
        let rows = &self.rows[range.start.min(self.rows.len())..range.end.min(self.rows.len())];
        let lines = rows
            .iter()
            .flat_map(|r| r.sub_rows.iter().map(move |sub| (r, sub)))
            .map(|(r, sub)| {
                if sub.kind.is_heading() {
                    return vec![sub.cells.first().map_or_else(
                        || std::iter::once(0..0).collect(),
                        |cell| self.across(r, cell, &floor, across),
                    )];
                }
                sub.cells
                    .iter()
                    .enumerate()
                    .map(|(c, cell)| match self.columns.get(c) {
                        Some(col) if col.weight > 0 => self.breaks(cell, &floor, avail[c]),
                        _ => std::iter::once(0..cell.text.len()).collect(),
                    })
                    .collect()
            })
            .collect();
        (edges, lines)
    }

    /// The list-area rows the rows `range` take on a page with `area` on `sheet`: each printed line as many as its cell
    /// of the most lines breaks into, counted as [`MeasuredTable::page`] breaks them.
    pub fn lines(&self, range: Range<usize>, area: &ListArea, sheet: SheetMap) -> i64 {
        let rows = &self.rows[range.start.min(self.rows.len())..range.end.min(self.rows.len())];
        let floor = self.floor_for(sheet);
        let across = avail_page_width(area.left, area.right, sheet);
        // Where no header lacks room and no text of the rows is cut, each row has the lines it has at the weights' edges,
        // counted once for every page: a column the page widens so that a text need not shrink breaks no line, and one
        // that gives room keeps the full size of its texts.
        let base = self.base(area, sheet);
        let at = range.start.min(self.rows.len());
        let rows_base = &base.rows[at..at + rows.len()];
        let total: usize = if !base.headers && rows_base.iter().all(|(cut, _)| !cut) {
            rows_base.iter().map(|(_, lines)| lines).sum()
        } else {
            let edges = self.edges(range.clone(), area, sheet);
            let avail: Vec<i64> = (0..self.columns.len())
                .map(|c| avail_page_width(edges[c], edges[c + 1], sheet))
                .collect();
            rows.iter()
                .map(|r| self.row_lines(r, &avail, across, &floor))
                .sum()
        };
        i64::try_from(total).unwrap_or(i64::MAX)
    }

    /// The lines `row` takes in columns of the widths `avail` (headings `across`): each printed line as many as its
    /// cell of the most lines breaks into.
    fn row_lines(&self, row: &MeasuredRow, avail: &[i64], across: i64, floor: &TextStyle) -> usize {
        let count = |cell: &MeasuredCell, avail: i64| {
            if avail <= 0 || self.bound(cell, floor.size) <= avail {
                1
            } else {
                self.breaks(cell, floor, avail).len()
            }
        };
        row.sub_rows
            .iter()
            .map(|sub| {
                if sub.kind.is_heading() {
                    return sub
                        .cells
                        .first()
                        .map_or(1, |cell| self.across(row, cell, floor, across).len());
                }
                sub.cells
                    .iter()
                    .enumerate()
                    .filter(|(c, _)| self.columns.get(*c).is_some_and(|col| col.weight > 0))
                    .map(|(c, cell)| count(cell, avail[c]))
                    .max()
                    .unwrap_or(1)
                    .max(1)
            })
            .sum()
    }

    /// The rows at the weights' edges of a page with `area` on `sheet`, worked out once for every page: whether a header
    /// lacks room or is cut there, and each row's lines there and whether a text of it is cut (where the page then
    /// widens its columns, [`MeasuredTable::edges`]).
    fn base(&self, area: &ListArea, sheet: SheetMap) -> Arc<BaseLines> {
        let mut held = self.base.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = held.iter().find(|b| b.area == *area && b.sheet == sheet) {
            return Arc::clone(b);
        }
        let floor = self.floor_for(sheet);
        let across = avail_page_width(area.left, area.right, sheet);
        let edges = column_edges_in(&self.columns, area.left, area.right);
        let avail: Vec<i64> = (0..self.columns.len())
            .map(|c| avail_page_width(edges[c], edges[c + 1], sheet))
            .collect();
        let pad = 2 * CELL_PADDING.0;
        let width = |adv: i64| sheet.scale_len(Nm(adv + pad)).0 + 64;
        let headers = self.columns.len() >= 2
            && self.columns.iter().enumerate().any(|(c, col)| {
                col.weight > 0 && !col.header.is_empty() && {
                    let header = &self.headers[c];
                    let base_width = edges[c + 1].0 - edges[c].0;
                    let fits = |adv: i64| avail[c] > 0 && adv <= avail[c] && width(adv) <= base_width;
                    !fits(self.bound(header, floor.size)) && !fits(self.advance(header, floor.size))
                }
            });
        let rows = self
            .rows
            .iter()
            .map(|r| {
                let cut = self.columns.len() >= 2
                    && r.sub_rows.iter().filter(|sub| !sub.kind.is_heading()).any(|sub| {
                        sub.cells.iter().enumerate().any(|(c, cell)| {
                            self.columns.get(c).is_some_and(|col| col.weight > 0)
                                && !cell.text.is_empty()
                                && (avail[c] <= 0 || !self.fits(cell, &floor, avail[c]))
                        })
                    });
                // A row with a cut text is counted on the page's own edges.
                (
                    cut,
                    if cut {
                        0
                    } else {
                        self.row_lines(r, &avail, across, &floor)
                    },
                )
            })
            .collect();
        let b = Arc::new(BaseLines {
            area: *area,
            sheet,
            headers,
            rows,
        });
        held.push(Arc::clone(&b));
        b
    }

    /// The list-area rows the heading text `lead` (an index into the table's `leads`) takes across a page with `area`
    /// on `sheet`, as a heading row of [`MeasuredTable::lines`] does.
    pub fn lead_lines(&self, lead: usize, area: &ListArea, sheet: SheetMap) -> i64 {
        let Some(cell) = self.leads.get(lead) else {
            return 0;
        };
        let across = avail_page_width(area.left, area.right, sheet);
        let n = self.breaks(cell, &self.floor_for(sheet), across).len();
        i64::try_from(n).unwrap_or(1)
    }

    /// The printed rows of a page that prints the heading texts `leads` (indices into the table's `leads`) above the
    /// rows `range` on `area`, and its column edges: each line broken as [`MeasuredTable::lines`] counts it, a data
    /// row's further lines [`TableRowKind::Continuation`] rows, a heading's [`TableRowKind::HeadingContinuation`] rows;
    /// `links` are the links of each printed line of `range` in order, put on the lines that print their spans.
    pub fn page(
        &self,
        leads: &[usize],
        range: Range<usize>,
        links: &[Vec<TableLink>],
        area: &ListArea,
        sheet: SheetMap,
    ) -> (Vec<TableRow>, Vec<Nm>) {
        let floor = self.floor_for(sheet);
        let across = avail_page_width(area.left, area.right, sheet);
        let heading = |out: &mut Vec<TableRow>, text: &str, lines: &[Range<usize>], first: Vec<TableLink>| {
            for (li, r) in lines.iter().enumerate() {
                out.push(TableRow {
                    kind: if li == 0 {
                        TableRowKind::Heading
                    } else {
                        TableRowKind::HeadingContinuation
                    },
                    cells: vec![text[r.clone()].to_owned()],
                    links: if li == 0 { first.clone() } else { Vec::new() },
                });
            }
        };
        let mut out = Vec::new();
        for cell in leads.iter().filter_map(|i| self.leads.get(*i)) {
            heading(
                &mut out,
                &cell.text,
                &self.breaks(cell, &floor, across),
                Vec::new(),
            );
        }
        let (edges, laid) = self.laid(range.clone(), area, sheet);
        let rows = &self.rows[range.start.min(self.rows.len())..range.end.min(self.rows.len())];
        let subs = rows.iter().flat_map(|r| &r.sub_rows);
        for (k, (sub, col_ranges)) in subs.zip(&laid).enumerate() {
            let row_links = links.get(k).map_or(&[][..], Vec::as_slice);
            if sub.kind.is_heading() {
                let text = sub.cells.first().map_or("", |c| c.text.as_str());
                heading(&mut out, text, &col_ranges[0], row_links.to_vec());
                continue;
            }
            let max_lines = col_ranges.iter().map(Vec::len).max().unwrap_or(1);
            for li in 0..max_lines {
                let mut cells = Vec::with_capacity(col_ranges.len());
                let mut line_links = Vec::new();
                for (c, ranges) in col_ranges.iter().enumerate() {
                    let full = sub.cells.get(c).map_or("", |cell| cell.text.as_str());
                    if let Some(r) = ranges.get(li) {
                        cells.push(full[r.clone()].to_owned());
                        let col_links: Vec<&TableLink> = row_links.iter().filter(|l| l.column == c).collect();
                        line_links.extend(remap_links(&col_links, c, full, ranges, li));
                    } else {
                        cells.push(String::new());
                    }
                }
                out.push(TableRow {
                    kind: if li == 0 {
                        TableRowKind::Data
                    } else {
                        TableRowKind::Continuation
                    },
                    cells,
                    links: line_links,
                });
            }
        }
        (out, edges)
    }
}

/// Lowers `view` (see the module documentation) into `area`, the list area of the page's frame. `sheet` is the frame
/// form's page-to-sheet map; the rows print in the default style of `styles`.
pub fn lower_table(
    view: &TableView,
    area: &ListArea,
    sheet: SheetMap,
    fonts: &FontSet,
    styles: &TextStyleTable,
) -> LoweredTable {
    let mut out = LoweredTable::default();
    if view.columns.is_empty() {
        return out;
    }
    let style = styles.resolve_or_default(DEFAULT_STYLE_KEY);
    let (left, right, top) = (area.left, area.right, area.header_top());

    let edges: Vec<Nm> = view
        .edges
        .clone()
        .filter(|e| e.len() == view.columns.len() + 1)
        .unwrap_or_else(|| {
            if view.note.is_some() {
                return column_edges_in(&view.columns, left, right);
            }
            let rows = view
                .rows
                .iter()
                .map(|r| MeasuredRowInput {
                    sub_rows: vec![(r.kind, r.cells.clone())],
                    note: false,
                })
                .collect();
            MeasuredTable::new(view.columns.clone(), rows, Vec::new(), sheet, fonts, styles).edges(
                0..view.rows.len(),
                area,
                sheet,
            )
        });
    // The table never runs below the form's list area: rows beyond the page's capacity are not drawn and
    // reported, instead of relying on the pagination's row count (FR-REP-039).
    let given = if view.note.is_some() { 1 } else { view.rows.len() };
    let row_count = given.min(usize::try_from(area.rows).unwrap_or(usize::MAX));
    if given > row_count {
        out.findings.push(TableFinding::TooManyRows {
            given,
            drawn: row_count,
        });
    }
    let bottom = Nm(top.0 + ROW_HEIGHT.0 * (i64::try_from(row_count).unwrap_or(0) + 1));
    let to_page = |x: Nm, y: Nm| sheet.unapply(Pt2::new(x, y));
    let rect = |x0: Nm, y0: Nm, x1: Nm, y1: Nm| Rect::from_points(to_page(x0, y0), to_page(x1, y1));
    let stroke = Stroke::solid(sheet.unscale_len(LINE_WIDTH));
    let line = |x0: Nm, y0: Nm, x1: Nm, y1: Nm| {
        Item::path(
            Path::line(to_page(x0, y0), to_page(x1, y1)),
            Some(stroke.clone()),
            None,
        )
    };
    let row_y = |i: usize| Nm(top.0 + ROW_HEIGHT.0 * i64::try_from(i).unwrap_or(0));

    // Header fill, then the grid.
    out.items.push(Item::path(
        Path::rect(rect(left, top, right, row_y(1))),
        None,
        Some(Brush::Solid(HEADER_FILL)),
    ));
    out.items.push(Item::path(
        Path::rect(rect(left, top, right, bottom)),
        Some(stroke.clone()),
        None,
    ));
    for i in 1..=row_count {
        if view.note.is_none() && i >= 2 && view.rows[i - 1].kind.is_continuation() {
            continue;
        }
        out.items.push(line(left, row_y(i), right, row_y(i)));
    }
    let spans: Vec<bool> = (0..=row_count)
        .map(|i| {
            // Row 0 is the header; a heading or note row spans.
            if i == 0 {
                false
            } else if view.note.is_some() {
                true
            } else {
                view.rows[i - 1].kind.is_heading()
            }
        })
        .collect();
    for (k, &x) in edges
        .iter()
        .enumerate()
        .skip(1)
        .take(edges.len().saturating_sub(2))
    {
        if view.columns[k - 1].weight == 0 {
            continue;
        }
        // The separator is drawn in runs of rows that do not span.
        let mut i = 0;
        while i <= row_count {
            if spans[i] {
                i += 1;
                continue;
            }
            let start = i;
            while i <= row_count && !spans[i] {
                i += 1;
            }
            out.items.push(line(x, row_y(start), x, row_y(i)));
        }
    }

    // Texts: the caption, the header, then the rows (or the note), then the legend.
    let styled = |out: &mut LoweredTable,
                  s: &str,
                  style: &TextStyle,
                  (x0, x1, y0): (Nm, Nm, Nm),
                  at: (Option<usize>, usize),
                  links: &[&TableLink]| {
        let cell = rect(x0, y0, x1, Nm(y0.0 + ROW_HEIGHT.0));
        push_cell(out, fonts, style, sheet, cell, s, at, links);
    };
    let text = |out: &mut LoweredTable,
                s: &str,
                x0: Nm,
                x1: Nm,
                y0: Nm,
                at: (Option<usize>, usize),
                links: &[&TableLink]| styled(out, s, &style, (x0, x1, y0), at, links);
    if let Some(caption) = view.caption.as_deref().filter(|_| area.caption) {
        let caption_style = styles.resolve(CAPTION_STYLE).unwrap_or(style);
        styled(
            &mut out,
            caption,
            &caption_style,
            (left, right, area.top),
            (None, 0),
            &[],
        );
    }
    for (c, col) in view.columns.iter().enumerate() {
        if col.weight > 0 {
            text(
                &mut out,
                &col.header,
                edges[c],
                edges[c + 1],
                row_y(0),
                (None, c),
                &[],
            );
        }
    }
    if let Some(note) = &view.note {
        text(&mut out, note, left, right, row_y(1), (None, 0), &[]);
    } else {
        for (r, row) in view.rows.iter().take(row_count).enumerate() {
            let y = row_y(r + 1);
            match row.kind {
                TableRowKind::Heading | TableRowKind::HeadingContinuation => {
                    let s = row.cells.first().map_or("", String::as_str);
                    text(&mut out, s, left, right, y, (Some(r), 0), &[]);
                }
                TableRowKind::Data | TableRowKind::Continuation => {
                    for (c, col) in view.columns.iter().enumerate() {
                        if col.weight == 0 {
                            continue;
                        }
                        let s = row.cells.get(c).map_or("", String::as_str);
                        let links: Vec<&TableLink> = row.links.iter().filter(|l| l.column == c).collect();
                        text(&mut out, s, edges[c], edges[c + 1], y, (Some(r), c), &links);
                    }
                }
            }
        }
    }
    if let Some(legend) = &view.legend {
        text(
            &mut out,
            legend,
            left,
            right,
            row_y(row_count + 1),
            (None, 0),
            &[],
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link of a cell that breaks onto two lines lands on the line that holds it: the link of the first line's text
    /// gives the second line nothing (its span lies wholly before that line), and the second line's its own. Before, the
    /// span of a link before the line was computed before it was judged empty, which underflowed (the command fuzzer's
    /// long run, seeds 6 and 8).
    #[test]
    fn a_link_before_a_line_gives_that_line_nothing() {
        let text = "alpha beta";
        let lines = [0..6, 6..10];
        let dest = Destination::Page(ew_ids::Uuid::from_u128(0x103));
        let first = TableLink {
            column: 2,
            span: Some(0..5),
            dest,
            target: false,
        };
        let second = TableLink {
            span: Some(6..10),
            ..first.clone()
        };
        let links = [&first, &second];
        assert_eq!(remap_links(&links, 2, text, &lines, 0), vec![first.clone()]);
        assert_eq!(
            remap_links(&links, 2, text, &lines, 1),
            vec![TableLink {
                span: Some(0..4),
                ..second.clone()
            }]
        );
    }

    use ew_dl::ItemKind;
    use ew_text::{Shaped, bundled};

    /// The oracle: the span box as it was computed before, with one shaping of the line's text up to each
    /// span end.
    fn span_quad_per_end(
        fonts: &FontSet,
        style: &TextStyle,
        text: &str,
        shaped: &Shaped,
        lines: &[Item],
        range: &Range<usize>,
    ) -> Option<[Pt2; 4]> {
        let m = fonts.vertical_metrics(style);
        let (k, line) = shaped
            .lines
            .iter()
            .enumerate()
            .find(|(_, l)| l.text.start <= range.start && range.end <= l.text.end)?;
        let travel = |end: usize| {
            let prefix = text.get(line.text.start..end)?;
            Some(fonts.shape(prefix, style, None).advance())
        };
        let (x0, x1) = (travel(range.start)?, travel(range.end)?);
        let to_parent = |q: Pt2| match &lines.get(k)?.kind {
            ItemKind::Glyphs(run) => Some(run.to_parent(q)),
            ItemKind::Group(g) => Some(g.transform.unwrap_or(ew_dl::Transform::IDENTITY).apply(q)),
            _ => None,
        };
        let corner = |x: Nm, y: Nm| to_parent(Pt2::new(x, y));
        Some([
            corner(x0, Nm(-m.ascent.0))?,
            corner(x0, m.descent)?,
            corner(x1, m.descent)?,
            corner(x1, Nm(-m.ascent.0))?,
        ])
    }

    /// A Folios text of 300 pages as `folios_spans` prints it, lists and runs mixed, and the spans of its linked pages
    /// (a run's two ends; "–" is 3 bytes).
    fn folios_300() -> (String, Vec<Range<usize>>) {
        let mut text = String::new();
        let mut spans = Vec::new();
        let mut page = 100;
        let mut listed = 0;
        let mut n = 0;
        while listed < 300 {
            if !text.is_empty() {
                text.push_str(", ");
            }
            let first = page.to_string();
            spans.push(text.len()..text.len() + first.len());
            text.push_str(&first);
            if n % 5 == 4 {
                // A run of four pages: its two ends span.
                let last = (page + 3).to_string();
                text.push('–');
                spans.push(text.len()..text.len() + last.len());
                text.push_str(&last);
                page += 3;
                listed += 4;
            } else {
                listed += 1;
            }
            page += 2;
            n += 1;
        }
        (text, spans)
    }

    /// One box per span, `None` where a span has none.
    type Quads = Vec<Option<[Pt2; 4]>>;

    /// `text` laid into `rect` as `push_cell` lays a cell (left-aligned), with the style at the size it was laid out in.
    fn lay(text: &str, rect: Rect, max_lines: usize) -> (Vec<Item>, Shaped, TextStyle) {
        let style = ew_text::builtin()
            .resolve(DEFAULT_STYLE_KEY)
            .expect("the default style");
        let shrink = Overflow::ShrinkToFit(ShrinkSpec {
            min_cap_height: MIN_CAP_HEIGHT,
            extra: Default::default(),
        });
        let spec = BoxSpec {
            rect,
            halign: -1,
            valign: 0,
            padding: CELL_PADDING,
            overflow: Some(&shrink),
            max_lines,
            sheet: SheetMap::IDENTITY,
            pixel: None,
        };
        let laid = lay_out(bundled(), text, &style, &spec);
        let style = style.with_size(laid.shaped.run.size);
        (laid.items, laid.shaped, style)
    }

    /// The span boxes of `text` laid into `rect` (as `push_cell` lays a cell) by `span_quads` and by the oracle.
    fn both(text: &str, spans: &[Range<usize>], rect: Rect, max_lines: usize) -> (Quads, Quads) {
        let fonts = bundled();
        let (items, shaped, style) = lay(text, rect, max_lines);
        let ranges: Vec<&Range<usize>> = spans.iter().collect();
        let new = span_quads(fonts.vertical_metrics(&style), text, &shaped, &items, &ranges);
        let old = spans
            .iter()
            .map(|r| span_quad_per_end(fonts, &style, text, &shaped, &items, r))
            .collect();
        (new, old)
    }

    /// The drawn extent of the glyphs of `span` in `text` laid into `rect`, through its line item, read from the drawn
    /// shaping alone: the glyphs of the span's line whose clusters start from the span's own cluster up to its end, each
    /// reaching to the next glyph's x (the last to the line's advance). `None` when the span covers no glyph.
    fn drawn_extent((items, shaped): (&[Item], &Shaped), span: &Range<usize>) -> Option<(Nm, Nm)> {
        let (k, line) = shaped
            .lines
            .iter()
            .enumerate()
            .find(|(_, l)| l.text.start <= span.start && span.end <= l.text.end)?;
        let ids: Vec<usize> = line.glyphs.clone().collect();
        let lo = ids
            .iter()
            .map(|&g| shaped.clusters[g])
            .filter(|&c| c <= span.start)
            .max()
            .unwrap_or(span.start);
        let inside: Vec<usize> = ids
            .iter()
            .copied()
            .filter(|&g| (lo..span.end).contains(&shaped.clusters[g]))
            .collect();
        let x = |g: usize| shaped.run.glyphs[g].x;
        let right = |g: usize| {
            if g + 1 < line.glyphs.end {
                x(g + 1)
            } else {
                line.advance
            }
        };
        let x0 = inside.iter().map(|&g| x(g)).min()?;
        let x1 = inside.iter().map(|&g| right(g)).max()?;
        let ItemKind::Glyphs(run) = &items[k].kind else {
            panic!("one face per line");
        };
        let at = |x: Nm| run.to_parent(Pt2::new(x, Nm::ZERO)).x;
        Some((at(x0), at(x1)))
    }

    fn mm(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
        let n = |v: i64| Nm(v * 1_000_000);
        Rect::from_points(Pt2::new(n(x0), n(y0)), Pt2::new(n(x1), n(y1)))
    }

    /// The x extent of a box (the tests' cells are not turned).
    fn xs(q: &Option<[Pt2; 4]>) -> (Nm, Nm) {
        let q = q.expect("a box");
        (q[0].x, q[2].x)
    }

    /// In digits (no kerning, one glyph per character) every box of a 300-folio cell equals the one a
    /// shaping per span end gives, in a cell that shrinks it and in one wide enough for it.
    #[test]
    fn the_spans_of_a_300_folio_cell_equal_a_shaping_per_span_end() {
        let (text, spans) = folios_300();
        assert!(text.contains("100, 102, 104, 106, 108–111, 113"), "{text}");
        for rect in [mm(0, 0, 30, 6), mm(0, 0, 20_000, 6)] {
            let (new, old) = both(&text, &spans, rect, 1);
            assert!(new.iter().all(Option::is_some));
            assert_eq!(new, old);
        }
    }

    /// A span's box is where its glyphs are drawn, kerning included. In "LT, Y, r, 7" the box of "L" ends at
    /// the x of the "T" kerned towards it, the box of "Y" at the "," kerned towards it, and the box of "r" at its ","
    /// likewise; each ends before the advance of its text shaped alone up to the span's end.
    #[test]
    fn a_kerned_pair_ends_the_box_at_the_next_glyph() {
        let text = "LT, Y, r, 7";
        let spans = [0..1, 4..5, 7..8];
        let (new, old) = both(text, &spans, mm(0, 0, 500, 6), 1);
        let style = ew_text::builtin()
            .resolve(DEFAULT_STYLE_KEY)
            .expect("the default style");
        let line = bundled().shape(text, &style, None);
        let widths: Vec<Nm> = new.iter().map(|q| Nm(xs(q).1.0 - xs(q).0.0)).collect();
        let drawn: Vec<Nm> = spans
            .iter()
            .map(|r| Nm(line.run.glyphs[r.end].x.0 - line.run.glyphs[r.start].x.0))
            .collect();
        assert_eq!(widths, drawn);
        assert_eq!(widths, [Nm(1_600_200), Nm(1_606_550), Nm(803_275)]);
        let alone: Vec<Nm> = old.iter().map(|q| Nm(xs(q).1.0 - xs(q).0.0)).collect();
        assert_eq!(alone, [Nm(1_663_700), Nm(1_797_050), Nm(1_311_275)]);
    }

    /// A span gives the same box whatever else its line holds: a "fi" ligature, a CJK character or a
    /// combining mark later in the line change nothing.
    #[test]
    fn a_span_keeps_its_box_next_to_a_ligature_or_a_cjk_character() {
        let spans = [0..1, 4..5, 7..8, 10..11];
        let (plain, _) = both("LT, Y, r, 7", &spans, mm(0, 0, 500, 6), 1);
        for text in [
            "LT, Y, r, 7, fi",
            "LT, Y, r, 7, \u{4e2d}",
            "LT, Y, r, 7, e\u{301}",
        ] {
            let (new, _) = both(text, &spans, mm(0, 0, 500, 6), 1);
            assert_eq!(new, plain, "{text:?}");
        }
    }

    /// A 300-folio line with a CJK folio label among its digits: every span has its box at its glyphs' drawn
    /// extent, the boxes follow each other along the line, and the digit labels' boxes are those a shaping per end gives
    /// (no kerning between digits). `span_quads` takes no fonts, so it cannot shape per span end.
    #[test]
    fn a_folio_line_with_a_cjk_label_takes_its_boxes_from_the_drawn_glyphs() {
        let (digits, spans) = folios_300();
        let label = "\u{4e2d}7";
        let text = format!("{label}, {digits}");
        let shift = label.len() + 2;
        let spans: Vec<Range<usize>> = std::iter::once(0..label.len())
            .chain(spans.iter().map(|r| r.start + shift..r.end + shift))
            .collect();
        let (new, old) = both(&text, &spans, mm(0, 0, 20_000, 6), 1);
        let (items, shaped, _) = lay(&text, mm(0, 0, 20_000, 6), 1);
        let drawn: Vec<Option<(Nm, Nm)>> = spans.iter().map(|s| drawn_extent((&items, &shaped), s)).collect();
        assert_eq!(new.iter().map(|q| Some(xs(q))).collect::<Vec<_>>(), drawn);
        assert!(new.windows(2).all(|w| xs(&w[0]).1 <= xs(&w[1]).0));
        assert_eq!(new[1..], old[1..]);
    }

    /// A span inside a cluster covers the whole cluster: "f" of a "fi" ligature the ligature's glyph, "e" of "é" written
    /// with a combining mark the base and its mark; a span across a line break has no box.
    #[test]
    fn a_span_inside_a_cluster_covers_the_whole_cluster() {
        let text = "1.2 /3.4\nfi e\u{301}f";
        let spans = [0..3, 9..10, 9..11, 12..13, 12..15, 15..16, 6..12];
        let (new, _) = both(text, &spans, mm(0, 0, 500, 40), 3);
        assert!(new[..6].iter().all(Option::is_some));
        assert_eq!(new[1], new[2]);
        assert_eq!(new[3], new[4]);
        assert_eq!(new[6], None);
    }

    /// A cross-reference-like text of two lines that starts right-to-left is drawn with one base direction:
    /// its first line right-aligned in the run, its second reordered ("90" drawn first). Every span's box is its glyphs'
    /// drawn extent, not where its line would lie shaped alone.
    #[test]
    fn a_right_to_left_first_text_boxes_its_spans_where_they_are_drawn() {
        let text = "\u{5d0}\u{5d1} 1\n12345678 90";
        let spans = [0..2, 2..4, 0..4, 5..6, 7..15, 16..18];
        let (new, _) = both(text, &spans, mm(0, 0, 500, 40), 2);
        let (items, shaped, _) = lay(text, mm(0, 0, 500, 40), 2);
        let drawn: Vec<Option<(Nm, Nm)>> = spans.iter().map(|s| drawn_extent((&items, &shaped), s)).collect();
        assert!(drawn.iter().all(Option::is_some));
        assert_eq!(new.iter().map(|q| Some(xs(q))).collect::<Vec<_>>(), drawn);
        // The second line is reordered: "90" is drawn left of "12345678".
        assert!(xs(&new[5]).1 <= xs(&new[4]).0);
    }

    /// In a right-to-left line a span's box covers its glyphs' extent ("\u{5d0}" is drawn right of
    /// "\u{5d1}"), the two letters' boxes together make the word's, and a span that holds no glyph has no box.
    #[test]
    fn a_right_to_left_span_covers_its_glyphs_and_an_empty_span_has_no_box() {
        let text = "\u{5d0}\u{5d1} 7";
        let spans = [0..2, 2..4, 0..4, 2..2];
        let (new, _) = both(text, &spans, mm(0, 0, 500, 6), 1);
        let (alef, bet, word) = (xs(&new[0]), xs(&new[1]), xs(&new[2]));
        assert!(bet.1 <= alef.0, "{alef:?} {bet:?}");
        assert_eq!(word, (bet.0, alef.1));
        assert_eq!(new[3], None);
    }

    fn cols(weights: &[u32]) -> Vec<TableColumn> {
        weights
            .iter()
            .map(|&weight| TableColumn {
                header: String::new(),
                weight,
            })
            .collect()
    }

    #[test]
    fn column_edges_span_the_table_and_follow_the_weights() {
        // The house table, 16.31 to 277.27 mm.
        let (left, right) = (Nm(16_310_000), Nm(277_270_000));
        let column_edges = |c: &[TableColumn]| column_edges_in(c, left, right);
        let e = column_edges(&cols(&[1, 1, 2]));
        assert_eq!(e.first(), Some(&left));
        assert_eq!(e.last(), Some(&right));
        let w = right.0 - left.0;
        assert_eq!(e[1].0 - e[0].0, w / 4);
        assert_eq!(e[3].0 - e[2].0, w - w / 2);
        // Doc 09 §2.5: 16.31 | 79.73 | 214.90 | 277.27 mm.
        let toc = cols(&[63_420, 135_170, 62_370]);
        let e = column_edges(&toc);
        assert_eq!(e[1], Nm(79_730_000));
        assert_eq!(e[2], Nm(214_900_000));
        // The first flow column, 108.00 to 191.00 mm at 10 : 22 : 16 : 35: 10, 22, 16 and 35 mm.
        let e = column_edges_in(&cols(&[10, 22, 16, 35]), Nm(108_000_000), Nm(191_000_000));
        assert_eq!(
            e,
            [108_000_000, 118_000_000, 140_000_000, 156_000_000, 191_000_000].map(Nm)
        );
        // Zero weights and no columns do not panic.
        assert_eq!(column_edges(&[]), vec![left]);
        let e = column_edges(&cols(&[0, 0]));
        assert_eq!(e, vec![left, left, left]);
    }

    /// A cell breaks at a space only (`breaks_at`): never after a tag's hyphen, inside a part number, beside the "…" of a
    /// range or between a number and its unit; a word wider than the cell alone is broken between its characters.
    #[test]
    fn a_cell_breaks_at_a_space_but_never_inside_a_tag_a_range_or_a_number_with_its_unit() {
        let fonts = ew_text::bundled();
        let style = TextStyle::regular(Nm::from_mm(2));
        let floor = style.with_size(Nm::from_mm(1));
        let adv = |s: &str, st: &TextStyle| fonts.shape(s, st, None).advance().0;
        let tags = "-X1011:L1 … L3, -X1021:1 … 8, -X1031:U … W, -X1041:1, 3RT2015-1BB41 2.5 mm² 16 A";
        // A cell about as wide as a range: the text breaks over several lines.
        let avail = adv("-X1011:L1 … L3,", &style) + adv("-X", &style);
        let lines: Vec<&str> = break_lines(tags, fonts, &style, &floor, avail, adv(tags, &floor))
            .into_iter()
            .map(|r| &tags[r])
            .collect();
        assert!(lines.len() > 2, "{lines:?}");
        assert_eq!(
            lines.concat().replace(' ', ""),
            tags.replace(' ', ""),
            "nothing lost"
        );
        for l in &lines {
            assert!(
                !l.ends_with('-') && !l.starts_with(' ') && !l.ends_with(' '),
                "{lines:?}"
            );
            assert!(!l.starts_with('…') && !l.ends_with('…'), "{lines:?}");
            assert!(!l.ends_with("2.5") && !l.ends_with("16"), "{lines:?}");
        }
        assert!(lines.iter().any(|l| l.contains("3RT2015-1BB41")), "{lines:?}");
        // A word wider than the cell at the smallest size is broken between its characters, each piece fitting.
        let word = "EW-GEN-WIRE-0.75-DBU-EW-GEN-WIRE-0.75-DBU";
        let narrow = adv("EW-GEN", &floor);
        let pieces = break_lines(word, fonts, &style, &floor, narrow, adv(word, &floor));
        assert!(pieces.len() > 2);
        assert!(pieces.iter().all(|r| adv(&word[r.clone()], &floor) <= narrow));
    }

    /// Doc 09 §7 item 5: a note across the table that is too wide at the full size wraps at that size, as a longer note
    /// does, where it fitted at the smallest size and shrank before; so the notes under a list print at one size. A
    /// heading of that width still shrinks onto one line. The pagination counts the lines the page prints.
    #[test]
    fn a_note_too_wide_at_the_full_size_wraps_and_a_heading_shrinks() {
        let fonts = ew_text::bundled();
        let styles = ew_text::builtin();
        let style = styles.resolve_or_default(DEFAULT_STYLE_KEY);
        let (area, sheet) = (ListArea::house(false, false), SheetMap::IDENTITY);
        let across = avail_page_width(area.left, area.right, sheet);
        let adv = |s: &str, st: &TextStyle| fonts.shape(s, st, None).advance().0;
        let mut text = "Average demand".to_owned();
        while adv(&text, &style) <= across {
            text.push_str(" at the cycles typed");
        }
        let printed = |note: bool| {
            let rows = vec![MeasuredRowInput {
                sub_rows: vec![(TableRowKind::Heading, vec![text.clone()])],
                note,
            }];
            let table = MeasuredTable::new(cols(&[1, 1]), rows, Vec::new(), sheet, fonts, styles);
            assert!(adv(&text, &table.floor) <= across, "it would fit shrunk");
            let (printed, _) = table.page(&[], 0..1, &[], &area, sheet);
            assert_eq!(
                table.lines(0..1, &area, sheet),
                i64::try_from(printed.len()).unwrap()
            );
            printed
        };
        let note = printed(true);
        let kinds: Vec<TableRowKind> = note.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [TableRowKind::Heading, TableRowKind::HeadingContinuation]);
        assert!(note.iter().all(|r| adv(&r.cells[0], &style) <= across));
        assert_eq!(printed(false).len(), 1);
    }
}
