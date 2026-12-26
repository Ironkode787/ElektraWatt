// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `RowSet`: one row source for every consumer (doc 09 §2.3, ADR-0018).
//!
//! A row set holds **typed cells**: values, never strings. The display language, number format, tag form
//! and date format are applied by the consumer (late formatting, FR-I18N-009), so XLSX gets numbers as
//! numbers while a PDF prints "0,75 mm²" in an nl-NL export.
//!
//! Every row has a **stable [`RowId`]** derived from its source entity IDs (FR-REP-048): a device ID for a
//! device-list row, `(part, variant, mode)` for a BOM row, `(strip, terminal, level)` for a terminal row,
//! the target-side connection for a wire row. Tags are never row keys, so renumbering keeps row identity;
//! the ID keys back-links (FR-REP-042), the hidden `id` column of the Excel round trip (FR-EXP-004) and
//! revision deltas (FR-REV-015).

use std::fmt::{self, Write as _};
use std::ops::Range;

use ew_derive::{PageRef, Q};
use ew_ids::{Id, Uuid};
use ew_l10n::Text;
use ew_mltext::MlText;
use ew_model::Rev;
use ew_schema::{AnyId, ColourSpec, Date, Device, Function, OrderUnit, Placement, Representation, Unit};
use ew_units::{Dec3, Nm};

/// The frame-grid cell of a cross-reference target (`H16`), as `ew-derive` computes it.
pub type GridCell = ew_derive::Cell;

/// The rows of one report, in final order after filter, sort and grouping (doc 09 §2.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowSet {
    /// The column schema.
    pub columns: Vec<ColumnDef>,
    /// The rows: data, headings and, after grouping, group headers and footers.
    pub rows: Vec<Row>,
    /// The groups in order, each with its row range (header and footer included). Empty when the block
    /// does not group; pagination then treats the whole set as one group without a key.
    pub groups: Vec<GroupRange>,
    /// The revision the rows were computed at: `None` for Class I row sources, which are always fresh (the
    /// current revision; a revision in a memoised value would defeat early cut-off); `Some(rev)` for a
    /// Class II source such as the SQL projection (doc 09 §3.5).
    pub as_of: Option<Rev>,
    /// Whether the row source exists yet.
    pub status: RowSetStatus,
}

impl RowSet {
    /// An empty, derived row set with these columns.
    pub fn new(columns: Vec<ColumnDef>) -> RowSet {
        RowSet {
            columns,
            rows: Vec::new(),
            groups: Vec::new(),
            as_of: None,
            status: RowSetStatus::Derived,
        }
    }

    /// An empty row set whose source is not derived yet: the report has its columns but no rows, and the
    /// block paginates to one placeholder page.
    pub fn not_derived(columns: Vec<ColumnDef>, reason: NotDerived) -> RowSet {
        RowSet {
            status: RowSetStatus::NotDerived(reason),
            ..RowSet::new(columns)
        }
    }

    /// The position of the column with this key.
    pub fn column(&self, key: &str) -> Option<usize> {
        column_of(&self.columns, key)
    }

    /// The number of data rows (headings, group headers and footers excluded).
    pub fn data_rows(&self) -> usize {
        self.rows.iter().filter(|r| r.kind == RowKind::Data).count()
    }

    /// Whether the row source is derived.
    pub fn is_derived(&self) -> bool {
        self.status == RowSetStatus::Derived
    }
}

/// One group of an arranged row set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GroupRange {
    /// The group key as text in the project's source language (`{group}`, `{group.key}`).
    pub text: String,
    /// The group key cell.
    pub key: Cell,
    /// The rows of the group in [`RowSet::rows`].
    pub rows: Range<u32>,
}

/// Whether a row source exists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowSetStatus {
    /// The rows are derived.
    Derived,
    /// The rows are not derived yet; the set is empty.
    NotDerived(NotDerived),
}

/// Why a report has no row source yet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotDerived {
    /// The source is not supported in this build: a report kind without a row query, a user SQL report
    /// before 1.0, or a kind of a newer format.
    Unsupported(String),
    /// A query cycle: the row source read the page order (or the block's own pages) from inside the
    /// pagination (ADR-0002 decision 4); the text is the family that was already evaluating.
    Cycle(String),
}

impl NotDerived {
    /// The reason as a page or a box prints it, in every language of the list texts, in words: no family or kind name.
    /// The [`Display`](fmt::Display) form, which names them, is for the log and the command line.
    pub fn words(&self) -> MlText {
        crate::words::in_languages(&match self {
            NotDerived::Unsupported(_) => text!("not-derived-unsupported"),
            NotDerived::Cycle(_) => text!("not-derived-cycle"),
        })
    }
}

impl fmt::Display for NotDerived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotDerived::Unsupported(s) => write!(f, "not computed: `{s}` is not supported in this build"),
            NotDerived::Cycle(s) => write!(f, "not computed: query cycle in `{s}`"),
        }
    }
}

/// One column of a report.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColumnDef {
    /// The key: `{row.<key>}` in forms, the header of CSV and XLSX, sort and group keys.
    pub key: String,
    /// The cell type every data cell of the column has (or one of the absent values).
    pub ty: CellType,
    /// The header label in every language of the list texts ([`crate::words::in_languages`]); a list page prints it in
    /// the project's language (doc 09 §4.7) as the XLSX header does, the CSV header in English ([`ColumnDef::english`]).
    pub label: MlText,
    /// The relative printed width of the column in a paged table: the house report form splits its table
    /// width by these weights ([`ColumnDef::new`] gives [`ColumnDef::DEFAULT_WEIGHT`]). Not data: XLSX and CSV
    /// ignore it.
    pub weight: u32,
    /// The keys a block of the kind stored for this column under an earlier version of the kind: a stored column
    /// choice, sort key, grouping or row of one's own that names one of them is read as this column ([`column_of`],
    /// [`ColumnDef::stored_text`]). Empty for most columns.
    pub former: &'static [&'static str],
    /// The column of a wire's other end that pairs with this one (the To end's beside the From end's), and the heading
    /// both print under where a page prints each end on a line of its own ([`crate::per_end`]); `None` for most
    /// columns.
    pub other_end: Option<(String, MlText)>,
    /// The field of a part the column prints (`order_number`, a path of `ew_derive::part_fields`), which List
    /// columns… names with its group in Parts and the rows that lack it (doc 13 §3.7); `None` for most columns.
    pub part_field: Option<&'static str>,
    /// Whether a block that chooses no columns of its own leaves the column out of its print: List columns… offers it,
    /// unticked (doc 09 §3.8); the CSV and the other exports of the kind keep it. Read where the kind declares no
    /// [`printed`](crate::ReportKindDef::printed) list. `false` for most columns.
    pub offered: bool,
}

/// The column of `columns` a key stored on a block names: the column of that key, else the column that names it among
/// its former keys ([`ColumnDef::former`]); `None` for a key no column answers. The one reading of a stored key: the
/// printed columns, the sort, the grouping, the rows of one's own and List columns… read it here.
pub fn column_of(columns: &[ColumnDef], key: &str) -> Option<usize> {
    columns
        .iter()
        .position(|c| c.key == key)
        .or_else(|| columns.iter().position(|c| c.former.contains(&key)))
}

impl ColumnDef {
    /// The weight of a column that does not set one.
    pub const DEFAULT_WEIGHT: u32 = 10;

    /// A column with its heading, a text of the list texts (`text!("column-…")`).
    pub fn new(key: &str, ty: CellType, label: Text) -> ColumnDef {
        ColumnDef {
            key: key.to_owned(),
            ty,
            label: crate::words::in_languages(&label),
            weight: ColumnDef::DEFAULT_WEIGHT,
            former: &[],
            other_end: None,
            part_field: None,
            offered: false,
        }
    }

    /// This column, which a block prints only where it is ticked in List columns… ([`ColumnDef::offered`]).
    #[must_use]
    pub fn offered(mut self) -> ColumnDef {
        self.offered = true;
        self
    }

    /// This column, which prints the part's field at `path` (`ew_derive::part_fields`).
    #[must_use]
    pub fn of_part(mut self, path: &'static str) -> ColumnDef {
        self.part_field = Some(path);
        self
    }

    /// The English label: the header of the CSV and XLSX tables (data, the same in every project).
    pub fn english(&self) -> &str {
        "en-GB"
            .parse()
            .ok()
            .and_then(|en| self.label.get(&en))
            .unwrap_or_else(|| ew_derive::text_in(&self.label, None))
    }

    /// This column with printed-width weight `weight`.
    #[must_use]
    pub fn weighted(mut self, weight: u32) -> ColumnDef {
        self.weight = weight;
        self
    }

    /// This column of a wire's From end, whose To end's column is `key`; a page that prints each end on a line of its
    /// own prints both under `heading`.
    #[must_use]
    pub fn other_end(mut self, key: &str, heading: Text) -> ColumnDef {
        self.other_end = Some((key.to_owned(), crate::words::in_languages(&heading)));
        self
    }

    /// This column, which a block of an earlier version of its kind stored under the keys `keys`.
    #[must_use]
    pub fn formerly(mut self, keys: &'static [&'static str]) -> ColumnDef {
        self.former = keys;
        self
    }

    /// The text a row of one's own (`AddedRow::cells`) holds for this column: under its key, else under its former keys,
    /// those present joined by a space in the order the column names them; `None` when it holds none.
    pub fn stored_text(&self, q: &Q, cells: &std::collections::BTreeMap<String, MlText>) -> Option<MlText> {
        if let Some(t) = cells.get(&self.key).filter(|t| !t.is_empty()) {
            return Some(t.clone());
        }
        let parts: Vec<&str> = self
            .former
            .iter()
            .filter_map(|k| cells.get(*k))
            .map(|t| ew_derive::printed_text(q, t).trim())
            .filter(|t| !t.is_empty())
            .collect();
        (!parts.is_empty()).then(|| MlText::neutral(&parts.join(" ")))
    }
}

/// The value type of a column.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CellType {
    /// [`Cell::Text`].
    Text,
    /// [`Cell::Ident`].
    Ident,
    /// [`Cell::Number`].
    Number,
    /// [`Cell::Tag`].
    Tag,
    /// [`Cell::Folio`].
    Folio,
    /// [`Cell::Folios`].
    Folios,
    /// [`Cell::CellRef`].
    CellRef,
    /// [`Cell::Qty`].
    Qty,
    /// [`Cell::Colour`].
    Colour,
    /// [`Cell::Address`].
    Address,
    /// [`Cell::Date`].
    Date,
    /// [`Cell::Bool`].
    Bool,
    /// [`Cell::Range`].
    Range,
}

/// One row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    /// The stable identity.
    pub id: RowId,
    /// The row kind; each has its own row template in the form.
    pub kind: RowKind,
    /// One cell per column, in column order.
    pub cells: Vec<Cell>,
    /// The link destinations of cells.
    pub links: Vec<LinkRef>,
    /// The entities the row covers (the devices of a BOM row); manual exclusion and back-links read them.
    pub sources: Vec<AnyId>,
}

impl Row {
    /// A data row.
    pub fn data(id: RowId, cells: Vec<Cell>) -> Row {
        Row {
            id,
            kind: RowKind::Data,
            cells,
            links: Vec::new(),
            sources: Vec::new(),
        }
    }
}

/// The kind of a row (doc 09 §2.3).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RowKind {
    /// A data row.
    Data,
    /// A group header: the title of a profile table.
    GroupHeader,
    /// A group footer: a caption or note under a profile table.
    GroupFooter,
    /// A heading inside the rows (the cable headings of folio 906).
    Heading,
}

/// The stable identity of a row: the row's source entity IDs and discriminators (FR-REP-048).
///
/// Ordered component by component, which gives the deterministic tie-break of sorting.
///
/// # Text form
///
/// [`Display`](fmt::Display) prints the components joined by `/`, each typed and escaped: `e:<uuid>` for an
/// entity (lowercase, hyphenated), `i:<decimal>` for an index and `n:<name>` for a name, where every byte of
/// the name's UTF-8 that is not an ASCII letter, digit or one of `-_.~` is written `%XX` (uppercase hex).
/// So `/`, `:`, `%`, spaces and non-ASCII text never occur raw, and the form is **injective**: two different
/// IDs never print alike (`Name("a/b")` is `n:a%2Fb`, `[Name("a"), Name("b")]` is `n:a/n:b`). The empty ID
/// prints as the empty string. [`FromStr`](std::str::FromStr) reads exactly this form back.
///
/// This is the hidden `id` column of the Excel round trip (FR-EXP-004) and the key of revision deltas, so
/// the form is stable (FR-REP-048): a change to it breaks files written earlier.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RowId(pub Vec<RowKey>);

impl RowId {
    /// The ID of a row of exactly one entity.
    pub fn entity<T>(id: Id<T>) -> RowId {
        RowId(vec![RowKey::Entity(id.as_uuid())])
    }

    /// The ID with `key` appended.
    #[must_use]
    pub fn with(mut self, key: RowKey) -> RowId {
        self.0.push(key);
        self
    }

    /// The entity components.
    pub fn entities(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.0.iter().filter_map(|k| match k {
            RowKey::Entity(u) => Some(*u),
            _ => None,
        })
    }
}

impl RowId {
    /// Parses the text form written by [`Display`](fmt::Display); see [`RowId`].
    ///
    /// # Errors
    ///
    /// [`RowIdParseError`] for an unknown component tag, an entity that is not a canonical (lowercase,
    /// hyphenated) UUID, an index that is not a canonical `u32`, a raw character that must be escaped, an
    /// invalid `%` escape or a name that is not UTF-8 after unescaping.
    pub fn parse(s: &str) -> Result<RowId, RowIdParseError> {
        if s.is_empty() {
            return Ok(RowId(Vec::new()));
        }
        s.split('/')
            .map(parse_component)
            .collect::<Result<Vec<_>, _>>()
            .map(RowId)
    }
}

/// The text form of a [`RowId`] (see there): typed, `/`-joined and percent-escaped, hence injective.
impl fmt::Display for RowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, k) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            match k {
                RowKey::Entity(u) => write!(f, "e:{}", u.hyphenated())?,
                RowKey::Index(n) => write!(f, "i:{n}")?,
                RowKey::Name(s) => {
                    f.write_str("n:")?;
                    for &b in s.as_bytes() {
                        if is_unreserved(b) {
                            f.write_char(char::from(b))?;
                        } else {
                            write!(f, "%{b:02X}")?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

impl std::str::FromStr for RowId {
    type Err = RowIdParseError;

    fn from_str(s: &str) -> Result<RowId, RowIdParseError> {
        RowId::parse(s)
    }
}

/// Why a text is not a [`RowId`] (see [`RowId::parse`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowIdParseError {
    message: String,
}

impl RowIdParseError {
    fn new(message: impl Into<String>) -> RowIdParseError {
        RowIdParseError {
            message: message.into(),
        }
    }

    /// What is wrong, in English.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for RowIdParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid row ID: {}", self.message)
    }
}

impl std::error::Error for RowIdParseError {}

/// The bytes a name prints raw: ASCII letters and digits and `-_.~`.
fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

fn parse_component(c: &str) -> Result<RowKey, RowIdParseError> {
    let Some((tag, body)) = c.split_once(':') else {
        return Err(RowIdParseError::new(format!("component `{c}` has no type tag")));
    };
    match tag {
        "e" => {
            let u: Uuid = body
                .parse()
                .map_err(|_| RowIdParseError::new(format!("`{body}` is not a UUID")))?;
            if u.hyphenated().to_string() != body {
                return Err(RowIdParseError::new(format!(
                    "`{body}` is not a lowercase hyphenated UUID"
                )));
            }
            Ok(RowKey::Entity(u))
        }
        "i" => {
            let n: u32 = body
                .parse()
                .map_err(|_| RowIdParseError::new(format!("`{body}` is not a u32")))?;
            if n.to_string() != body {
                return Err(RowIdParseError::new(format!(
                    "`{body}` is not a canonical decimal"
                )));
            }
            Ok(RowKey::Index(n))
        }
        "n" => unescape(body).map(RowKey::Name),
        other => Err(RowIdParseError::new(format!("unknown component tag `{other}`"))),
    }
}

fn unescape(s: &str) -> Result<String, RowIdParseError> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            // Only the canonical form `%XX` with uppercase hex parses, so `parse(display(id)) == id` and no two
            // texts name one id.
            let hex = |k: usize| {
                bytes
                    .get(k)
                    .filter(|d| d.is_ascii_digit() || (b'A'..=b'F').contains(d))
                    .and_then(|d| char::from(*d).to_digit(16))
            };
            let (Some(hi), Some(lo)) = (hex(i + 1), hex(i + 2)) else {
                return Err(RowIdParseError::new(
                    "a `%` is not followed by two uppercase hex digits",
                ));
            };
            out.push(u8::try_from(hi * 16 + lo).unwrap_or(0));
            i += 3;
        } else if is_unreserved(b) {
            out.push(b);
            i += 1;
        } else {
            return Err(RowIdParseError::new(format!(
                "byte 0x{b:02X} in a name must be written as %{b:02X}"
            )));
        }
    }
    String::from_utf8(out).map_err(|_| RowIdParseError::new("a name is not valid UTF-8 after unescaping"))
}

/// One component of a [`RowId`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RowKey {
    /// A source entity.
    Entity(Uuid),
    /// A position or level (a terminal level, a channel number).
    Index(u32),
    /// A literal discriminator (`"component"`, `"group-header"`).
    Name(String),
}

/// One typed cell (doc 09 §2.3). Formatting happens in the consumer ([`crate::render`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cell {
    /// Multi-language text.
    Text(MlText),
    /// An identifier or code printed as is (part number, order code, potential name).
    Ident(String),
    /// An integer (a BOM position, a count).
    Number(i64),
    /// A device, printed in full or displayed form per the column setting.
    Tag(Id<Device>),
    /// A text that names devices (a wire's end, a cable's ends), each printed as the page leaves its location out or not.
    Named(crate::Named),
    /// A page of the page order (drawn, divider or generated), printed as its folio label.
    Folio(PageRef),
    /// Several pages, in page order (the "Folios" column of the BOM).
    Folios(Vec<PageRef>),
    /// A frame-grid cell on a page (`101-H16`).
    CellRef(PageRef, GridCell),
    /// An exact quantity with its unit.
    Qty(Dec3, QtyUnit),
    /// A colour: one code, or two (GNYE).
    Colour(ColourSpec),
    /// A PLC address as text (typed once `ew-plcaddr` has its address type).
    Address(String),
    /// A date.
    Date(Date),
    /// A flag.
    Bool(bool),
    /// A tag list, compressed at render time (doc 09 §3.6, FR-REP-046).
    Range(Vec<Id<Device>>),
    /// A value still to be decided ("TBD"; listed in open items, blocks release).
    Tbd,
    /// A value that cannot be derived.
    Missing(MissingReason),
    /// A Class II value computed at an older revision; printed with "≈", refused in release exports.
    Stale(Box<Cell>, Rev),
    /// No value.
    Empty,
}

impl Cell {
    /// An identifier printed as is; [`Cell::Empty`] for an empty text.
    pub fn ident(text: &str) -> Cell {
        if text.is_empty() {
            Cell::Empty
        } else {
            Cell::Ident(text.to_owned())
        }
    }

    /// `cell` as a value that no longer valids when `stale` (a wire's length along a way that no longer valids, doc 12
    /// §8.5; a tube's estimated length, doc 11 §2.4 rule 5): printed after "≈". The one wrapper of the wire list's, the
    /// cut list's, the tube list's, the parts list's and the consumables' lengths; a stale way stores no revision, so the
    /// cell names none.
    pub fn stale_if(cell: Cell, stale: bool) -> Cell {
        if stale {
            Cell::Stale(Box::new(cell), Rev(0))
        } else {
            cell
        }
    }

    /// A length in metres to the millimetre, cut toward zero: the cable overview's and the fluid list's lengths.
    pub fn metres(n: Nm) -> Cell {
        Cell::Qty(Dec3(n.0 / 1_000_000), QtyUnit::Unit(Unit::M))
    }
}

/// The unit of a [`Cell::Qty`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum QtyUnit {
    /// A pure number.
    None,
    /// A physical unit (doc 03 §3.2).
    Unit(Unit),
    /// An order unit (piece, metre, set).
    Order(OrderUnit),
    /// A gauge (`14 AWG`, `250 kcmil`) whose area in mm² the quantity is: a page prints both under a heading of mm²
    /// (`14 AWG (2.08)`), every export writes the gauge alone (FR-CON-032), and the area sorts it among the sizes in mm².
    Gauge(String),
    /// A pure number rounded to so many decimal places, which it prints with every one of them (`747.0` beside `711.3`):
    /// one column of figures prints one number of decimals (doc 11 §5.7 rule 15 rounds them where they are printed).
    Places(u8),
}

/// Why a [`Cell::Missing`] value is missing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MissingReason {
    /// A cable or wire length ("length missing", FR-REP-013).
    Length,
    /// A part assignment.
    Part,
    /// A cross-section.
    CrossSection,
    /// A colour.
    Colour,
    /// A manufacturer: the part's manufacturer copy is absent and the reference keeps no key.
    Manufacturer,
}

/// The destination of one cell's link: the PDF turns it into a link annotation, the canvas into a jump.
///
/// A link covers the whole cell's text (`item: None`) or one listed item of it (`item: Some(n)`, the n-th page of a
/// [`Cell::Folios`] list): the item's link covers only that item's printed span, and a page
/// inside a printed run ("203–206": 204, 205) has no span and draws no link.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkRef {
    /// The column of the cell.
    pub column: u16,
    /// The listed item the link covers (the n-th page of a `Folios` cell), or `None` for the whole cell.
    pub item: Option<u16>,
    /// The destination.
    pub target: LinkTarget,
}

impl LinkRef {
    /// A link over the whole cell of `column`.
    pub fn whole(column: usize, target: LinkTarget) -> LinkRef {
        LinkRef {
            column: u16::try_from(column).unwrap_or(u16::MAX),
            item: None,
            target,
        }
    }

    /// A link over the `item`-th listed item of the cell of `column`; `None` when the column or the item index does not
    /// fit a `u16` (such a link is not made: a saturated index would draw over another item).
    pub fn item(column: usize, item: usize, target: LinkTarget) -> Option<LinkRef> {
        Some(LinkRef {
            column: u16::try_from(column).ok()?,
            item: Some(u16::try_from(item).ok()?),
            target,
        })
    }
}

/// A link destination.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LinkTarget {
    /// The main representation of a device.
    MainRep(Id<Device>),
    /// A connection point.
    Cp {
        /// The function.
        function: Id<Function>,
        /// The CP index.
        idx: u16,
    },
    /// A page.
    Page(PageRef),
    /// One representation (a device's placement on a given page).
    Rep(Id<Representation>),
    /// A device as placed on a panel layout page, its footprint there; the row that links to it is where that device's
    /// Follow reference on the layout goes back to (a legend list's row, doc 12 §5.4).
    Placement(Id<Placement>),
    /// A part's Order number in Parts, where it is typed (a list's Order number cell, doc 13 §3.7).
    PartField(Id<ew_schema::Part>),
}
