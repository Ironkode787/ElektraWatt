// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Pages, representations and report blocks (doc 03 §6, doc 09 §2.2): `page` (rank 30) and its
//! page-owned `representation` (33), and `report_block` (45).
//!
//! Strings are NFC (doc 05 §3.1): `MlText` and `Ident` members reject other text, and plain `String`
//! members are normalised with every other string by the loader's [`normalize_nfc`](crate::normalize_nfc)
//! pass before typed reading.

use std::collections::BTreeMap;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_units::{Angle2, Grid, Nm, Orient2, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::json::{Extra, de_extra, is_default, is_false, is_v1, v1};
use crate::library::{AnchorPolicy, Dir4, FormDef, Primitive, RepType, SymbolCp, SymbolDef};
use crate::proxy::{Angle2S, GridS, IdentS, MlTextS, NmS, Orient2S, Pt2S, UuidS};
use crate::set::{KeyedList, Set, keyed};
use crate::track::open_enum;
use crate::value::{AnyId, Bounds, SourceRef, StructureAssignment};
use crate::{Function, Section, UserPropValue};

// ---------------------------------------------------------------------------------------------------------
// Page

/// The connection grid a page takes for the grid `grid`: at least 1 mm, since a finer step makes every loop over a
/// page's grid points endless, and at most 100 mm. Whatever gives a page a grid passes here: the reader of a [`Page`],
/// and the commands with a grid of their own.
pub fn page_grid(grid: Grid) -> Grid {
    let at = |mm: u128| u128::from(grid.den()) * mm * 1_000_000;
    let step = u128::from(grid.num());
    if step < at(1) {
        Grid::MM1
    } else if step > at(100) {
        Grid::MM100
    } else {
        grid
    }
}

fn de_page_grid<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Grid, D::Error> {
    Grid::deserialize(deserializer).map(page_grid)
}

/// One drawn sheet (doc 03 §6, rank 30). It stores no revision, Prev/Next or title-block text (D-05, D-06);
/// `title` is the page description and `description_override` the rare override of the project
/// description.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Page {
    /// The record ID.
    #[schemars(with = "UuidS")]
    pub id: Id<Page>,
    /// Per-kind schema version `$v`, omitted when 1.
    #[serde(rename = "$v", default = "v1", skip_serializing_if = "is_v1")]
    pub v: u16,
    /// Folio: section, number and optional label (sparse; FR-PAG-005, FR-PAG-006).
    pub folio: Folio,
    /// Page type (FR-PAG-001).
    pub kind: PageType,
    /// Structure assignment per aspect.
    #[serde(default, skip_serializing_if = "StructureAssignment::is_empty")]
    pub structure: StructureAssignment,
    /// Frame override (FR-PAG-018).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub form: Option<Id<FormDef>>,
    /// The page description and TOC title (FR-PAG-010).
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
    /// Override of the project description in the title block (D-06; reported by EW-CORE-023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<MlTextS>")]
    pub description_override: Option<MlText>,
    /// Drawing scale; default not to scale.
    #[serde(default, skip_serializing_if = "is_default")]
    pub scale: Scale,
    /// The page's snap grid, at least 1 mm and at most 100 mm.
    #[serde(deserialize_with = "de_page_grid")]
    #[schemars(with = "GridS")]
    pub grid: Grid,
    /// Import provenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ref: Option<SourceRef>,
    /// The page's values of the project's fields of scope page (doc 09 §2.10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_props: Vec<UserPropValue>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The folio of a page (doc 03 §6).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Folio {
    /// The section, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub section: Option<Id<Section>>,
    /// The folio number.
    pub number: u32,
    /// A label such as "101a" or "101.1".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub label: Option<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Page type (FR-PAG-001). `report` pages are always generated, never stored.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "PageType")]
pub enum PageType {
    /// Title page (cover form).
    TitlePage,
    /// Table of contents.
    TableOfContents,
    /// Section divider.
    SectionDivider,
    /// Graphic page without electrical meaning.
    Graphic,
    /// Single-line diagram.
    SingleLine,
    /// Multi-line schematic.
    MultiLine,
    /// Overview.
    Overview,
    /// Bus topology.
    BusTopology,
    /// Fluid-power schematic.
    Fluid,
    /// Assembly overview.
    AssemblyOverview,
    /// Panel layout.
    PanelLayout,
    /// 3D model view.
    ModelView,
    /// External document.
    ExternalDocument,
    /// Report (generated only).
    Report,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl PageType {
    /// Whether the page is a schematic: a multi-line or a single-line diagram.
    pub fn is_schematic(&self) -> bool {
        matches!(self, PageType::MultiLine | PageType::SingleLine)
    }
}

/// The scale of a page (doc 03 §6): `"not_to_scale"` (the default, omitted) or `{"one_to": n}` for 1:n.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Scale")]
pub enum Scale {
    /// Not to scale (schematics).
    #[default]
    NotToScale,
    /// 1:n (layout pages: "1:10" on 902).
    // n is at least 1 in the schema; the reader still takes a 1:0, which is drawn 1:1.
    OneTo(#[schemars(range(min = 1))] u32),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

// ---------------------------------------------------------------------------------------------------------
// Representation

/// One drawing of one or more functions on a page (ADR-0006, doc 03 §6, rank 33). An unplaced function has
/// no representation; panel fronts are derived, never stored.
///
/// Not in v0: `assembly_view` (assembly overviews).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Representation {
    /// The record ID.
    #[schemars(with = "UuidS")]
    pub id: Id<Representation>,
    /// Per-kind schema version `$v`, omitted when 1.
    #[serde(rename = "$v", default = "v1", skip_serializing_if = "is_v1")]
    pub v: u16,
    /// The functions drawn, in model order.
    #[schemars(with = "Vec<UuidS>")]
    pub functions: Vec<Id<Function>>,
    /// The page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// The symbol copy.
    #[schemars(with = "UuidS")]
    pub symbol: Id<SymbolDef>,
    /// The stored symbol variant (contact-image and CP variants); orientation variants A–H are derived.
    #[serde(default, skip_serializing_if = "is_default")]
    pub variant: u8,
    /// Insertion point.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// Orientation.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "Orient2S")]
    pub orient: Orient2,
    /// Representation type; default multi-line.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rep_type: RepType,
    /// Symbol CP → function CP, keyed by symbol CP.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub pin_map: KeyedList<PinMapEntry>,
    /// Text-slot overrides only, keyed by slot.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub text_slots: KeyedList<SlotOverride>,
    /// Named slot set of the symbol (FR-SYM-012).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub arrangement: Option<Ident>,
    /// The cross-reference anchor policy of this representation (FR-SYM-010, D-14); absent: the symbol
    /// copy's policy. Set by `rep.set_anchor_policy`; an optional member without cascade semantics, additive
    /// within format 0.1 (ADR-0011 amendment 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<AnchorPolicy>,
    /// Black-box outline and CPs, drawn with the built-in symbol `ew.gen.blackbox`.
    #[serde(rename = "box", default, skip_serializing_if = "Option::is_none")]
    pub box_: Option<BoxSpec>,
    /// Import provenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ref: Option<SourceRef>,
    /// Keep in place (doc 06a §2.4): Arrange and route leaves the symbol where it stands and arranges the others
    /// around it; moving it by hand is unaffected. Written only when set; an optional member appended after the
    /// released ones, additive within format 0.1 (ADR-0011 amendment 6).
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// The places the program keeps for texts of the symbol that an edit elsewhere would have moved (doc 06a §5.5),
    /// keyed by slot; the program's alone, where a slot override ([`Representation::text_slots`]) is a person's, an
    /// import's or a command's ([`SlotOverride::by_program`]), which wins over a kept place of its slot. Written only
    /// when it holds a text; an optional member appended after the released ones, additive within format 0.1 (ADR-0011
    /// amendment 6): an older build keeps it and places the texts itself.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub kept_texts: KeyedList<KeptText>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl Representation {
    /// The function CP `(function, idx)` that the symbol CP `cp` of this representation's symbol stands for: its
    /// `pin_map` entry, else CP `cp.fn_cp` of the first function; `None` when neither names a function, and for a CP
    /// of a bus symbol that names its interface ([`SymbolCp::interface`]) without a pin-map entry: only the drawn
    /// functions' bus ports tell its function, which the pin map a page draws the representation with holds
    /// (`ew_derive::bus_pins`).
    pub fn fn_cp_of(&self, cp: &SymbolCp) -> Option<(Id<Function>, u16)> {
        match self.pin_map.get(&cp.idx) {
            Some(p) => Some((p.function, p.idx)),
            None if cp.interface.is_some() => None,
            None => Some((*self.functions.first()?, cp.fn_cp)),
        }
    }
}

/// One pin-map entry: symbol CP `symbol_cp` draws CP `idx` of `function`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PinMapEntry {
    /// The symbol's CP index.
    pub symbol_cp: u16,
    /// The function.
    #[schemars(with = "UuidS")]
    pub function: Id<Function>,
    /// The function's CP index.
    pub idx: u16,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An override of one text slot of the symbol (by index into `SymbolDef.text_slots`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SlotOverride {
    /// The slot index.
    pub slot: u16,
    /// Moved position, in symbol coordinates (before the representation's orientation is applied).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Pt2S>")]
    pub pos: Option<Pt2>,
    /// Rotated text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Angle2S>")]
    pub angle: Option<Angle2>,
    /// Shown or hidden against the symbol's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// A command of the program chose the position and the angle (Drive a cylinder, doc 11 §7.1 rule 9), so what the text
    /// then lies on is counted (doc 06a §5.4); absent: a person or an import did. A person who moves the text takes it
    /// away. An optional member, additive within format 0.1 (ADR-0011 amendment 6): an older build keeps it and places
    /// the text alike.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_program: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The place the program keeps for one text of a symbol (doc 06a §5.5 rule 1): the box it stood in.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct KeptText {
    /// The slot index.
    pub slot: u16,
    /// The box, relative to the representation's position, along the page's axes (not turned with the symbol).
    pub rect: Bounds,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The outline, CPs and inner graphics of a black box (doc 03 §6).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoxSpec {
    /// The outline polygon.
    #[schemars(with = "Vec<Pt2S>")]
    pub outline: Vec<Pt2>,
    /// The box CPs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cps: Vec<BoxCp>,
    /// Graphics inside the box.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inner: Vec<Primitive>,
    /// A valve terminal's box drawn as its valve positions (doc 11 §3.2): one cell per position in a row, each
    /// `pitch` wide; absent: a free box. An optional member without cascade semantics (ADR-0011 amendment 6): an
    /// older build keeps it and draws the outline alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<BoxSlots>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The cells of a valve terminal's box ([`BoxSpec::slots`]): the cells stand left to right after the supply end, each
/// `pitch` wide; their content is derived from the terminal's valve positions, never stored.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoxSlots {
    /// The width of one cell.
    #[schemars(with = "NmS")]
    pub pitch: Nm,
    /// The terminal's cell this box begins at, from 1, where the terminal is drawn in parts on several fluid pages
    /// (doc 11 §3.2, *A terminal over several pages*): the box holds the cells from it up to the cell before the next
    /// part's beginning. Absent: the box holds every cell. An optional member without cascade semantics (ADR-0011
    /// amendment 10): an older build keeps it and draws every cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_position: Option<u32>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One CP of a black box: function CP index, position and direction.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoxCp {
    /// The function CP index.
    pub idx: u16,
    /// Position relative to the representation.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// The direction a wire leaves the CP.
    pub dir: Dir4,
    /// The pin's name on a box whose device has no part, or whose part names no pins (a placeholder): the box's
    /// function has a CP of this index with this designation, and when a part leaves or names no pins each box pin
    /// takes the name it printed so a later part still pairs it by name. Absent on a box of a part with pins, whose
    /// pins are the part's. An optional member without cascade semantics (ADR-0011 amendment 6): an older build keeps
    /// it and draws the pin unnamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub name: Option<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

// ---------------------------------------------------------------------------------------------------------
// Report block

/// A report placed in the page order (doc 03 §6, doc 09 §2.2, rank 45). Page-oriented blocks live in
/// `report-blocks.jsonl`, embedded blocks in the file of `embedded.page`. Its pages are derived.
///
/// Not in v0: `filter` (typed predicate or rhai expression, FR-EXT-011), `Kind.params`, the header and
/// footer rows of `group`, and `EmbedSpec.overflow`; their encodings are open (doc 09).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReportBlock {
    /// The record ID; generated pages are `v5(id, page_index)`.
    #[schemars(with = "UuidS")]
    pub id: Id<ReportBlock>,
    /// Per-kind schema version `$v`, omitted when 1.
    #[serde(rename = "$v", default = "v1", skip_serializing_if = "is_v1")]
    pub v: u16,
    /// The row source.
    pub source: ReportSource,
    /// Explicit include and exclude lists (FR-REP-027).
    #[serde(default, skip_serializing_if = "ManualSelection::is_empty")]
    pub manual: ManualSelection,
    /// Sort keys, natural collation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<SortKey>,
    /// Grouping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupSpec>,
    /// The first page's form; its `continuation` names the next.
    #[schemars(with = "UuidS")]
    pub form: Id<FormDef>,
    /// The section; absent from a legend list (`layout_page`), whose pages stand in its layout page's section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub section: Option<Id<Section>>,
    /// The first folio (907). Required for a page-oriented block (the model's rule EW-INV-014
    /// enforces it), ignored when `embedded` is set (doc 09 §2.2, decision ID-16), absent from a legend list
    /// (`layout_page`), whose pages are numbered after its layout page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_folio: Option<u32>,
    /// Continuation numbering; default sub-pages 907, 907.1 … (FR-PAG-030).
    #[serde(default, skip_serializing_if = "is_default")]
    pub continuation: ContinuationPolicy,
    /// Page-title format ("Wire List {n}").
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
    /// What to print without rows; default no pages.
    #[serde(default, skip_serializing_if = "is_default")]
    pub empty: EmptyPolicy,
    /// Placement on a page for embedded blocks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<EmbedSpec>,
    /// The printed columns, in order: each a column of its report kind with its relative width and, optionally, a
    /// heading of its own; empty: the kind's own columns (doc 09 §2.2, §3.8). Additive: an older build prints the
    /// kind's columns (and, on an embedded block, keeps reading these).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ReportColumn>,
    /// Import provenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ref: Option<SourceRef>,
    // The members added after 0.3.0 follow the released ones, `source_ref` included (ADR-0011 amendment 4).
    /// The line printed above the table of each of the block's pages (doc 09 §3.8); empty: none. Additive.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub caption: MlText,
    /// The line printed under the table of each of the block's pages (doc 09 §3.8); empty: none. Additive.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub legend: MlText,
    /// Rows the model does not hold, kept in the block and listed with the kind's rows (doc 09 §3.8). Additive: an
    /// older build lists the kind's rows only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_rows: Vec<AddedRow>,
    /// The panel layout page a page block of kind `enclosure_legend` lists and follows: its rows are the surface that
    /// page shows, its pages are numbered after that page (doc 09 §2.2, §3.2; doc 12 §5.4). Additive: an older build
    /// keeps it and lists no rows for such a block, so prints no legend page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub layout_page: Option<Id<Page>>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One printed column of a report block (`ReportBlock.columns`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReportColumn {
    /// The column's key in the report kind's row set (`pos`, `tag`, `description`, …); a key the rows do not have
    /// prints nothing.
    pub key: String,
    /// The relative width.
    pub weight: u32,
    /// The printed heading; empty: the kind's own heading of the column. Additive.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub heading: MlText,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One row of a report block that the model does not hold (`ReportBlock.added_rows`, doc 09 §3.8).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AddedRow {
    /// The row's texts by column key (`terminal`, `label`, …); a column it does not name is empty, and a key the
    /// report kind does not have prints nowhere.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(with = "BTreeMap<String, MlTextS>")]
    pub cells: BTreeMap<String, MlText>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The row source of a report block: `{"kind": "<report kind>"}` or `{"sql_query": {"api", "file"}}`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ReportSource")]
pub enum ReportSource {
    /// A built-in report kind (doc 09 §2.4).
    Kind(ReportKind),
    /// A user SQL report in `reports/<file>.sql` (untrusted until the project is trusted).
    SqlQuery(SqlQuery),
    /// A source of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A user SQL report.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SqlQuery {
    /// The SQL projection API version (`"v1"`).
    pub api: String,
    /// The UUID naming `reports/<uuid>.sql`.
    #[schemars(with = "UuidS")]
    pub file: AnyId,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The built-in report kinds of the MVP (doc 09 §2.4); later kinds arrive as additive variants.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ReportKind")]
pub enum ReportKind {
    /// Colour and size tables (embedded).
    ProfileTables,
    /// PART DATA box (embedded).
    PartData,
    /// Table of contents.
    Toc,
    /// Structure-identifier and device-tag overview.
    StructureOverview,
    /// Summarised parts list.
    PartsSummary,
    /// Parts list per device part line.
    PartsList,
    /// Device list.
    DeviceList,
    /// Terminal diagram per strip.
    TerminalDiagram,
    /// Terminal-strip overview.
    TerminalOverview,
    /// Cable overview and per-cable diagrams.
    CableOverviewDiagrams,
    /// Wire list.
    WireList,
    /// PLC overview.
    PlcOverview,
    /// I/O assignment list.
    IoList,
    /// Potential overview.
    PotentialOverview,
    /// Revision overview.
    RevisionOverview,
    /// Open items.
    OpenItems,
    /// Numbering report.
    NumberingReport,
    /// Enclosure legend.
    EnclosureLegend,
    /// Check report.
    CheckReport,
    /// PLC card list (doc 10 §5, FR-REP-045).
    PlcCardList,
    /// Network address list (FR-BUS-008).
    NetworkAddressList,
    /// Bus overview, the generated bus topology overview (FR-REP-020, FR-BUS-007).
    BusOverview,
    /// Bus cable list (FR-BUS-008).
    BusCableList,
    /// IO-Link port list (FR-BUS-014).
    IolinkPortList,
    /// Safety I/O list (FR-PLC-041).
    SafetyIoList,
    /// Tube list (doc 11 §8.2, FR-FLU-012).
    TubeList,
    /// Tube cut list (FR-FLU-013): a block of a project made before the cut list prints the cut list's Tubes group.
    TubeCutList,
    /// Tube labels, one row per tube end (FR-FLU-013).
    TubeLabels,
    /// Valve-terminal configuration (FR-FLU-015).
    ValveTerminalConfig,
    /// Medium overview (FR-FLU-016).
    MediumOverview,
    /// Actuator list: one row per actuator with its valves, outputs and sensors (doc 11 §8.2, FR-FLU-036).
    ActuatorList,
    /// Air consumption: per supply its actuators' air, its leakage allowance and its units (doc 11 §8.2, FR-FLU-044).
    AirConsumption,
    /// Labels: every label of the workshop, in the order the fitter applies them (doc 13 §5.3).
    Labels,
    /// Assembly lists: per terminal strip the order the fitter mounts it in (doc 13 §6, FR-MFG-016).
    AssemblyList,
    /// Cut list: everything the fitter cuts to length (doc 13 §9.3, FR-MFG-030).
    CutList,
    /// Consumables: what the wires consume, ferrules and markers (doc 13 §3.6, FR-MFG-049).
    Consumables,
    /// Hole table: every hole of every surface, numbered left to right (doc 13 §9.2, FR-MFG-029).
    HoleTable,
    /// Order list: every part of the job once, with its order number and what its quantity is counted from (doc 13
    /// §3.7, FR-REP-025).
    OrderList,
    /// A kind of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl ReportKind {
    /// The kind's stored spelling (`parts_summary`, as `report-blocks.jsonl` writes it); `None` for a kind of a newer
    /// format.
    pub fn name(&self) -> Option<&'static str> {
        let stored = serde_json::to_value(self).ok()?;
        Self::names()
            .iter()
            .copied()
            .find(|name| Some(*name) == stored.as_str())
    }

    /// The stored spelling of every kind of this build, in the enum's order: the one list of report kinds.
    pub fn names() -> &'static [&'static str] {
        crate::track::variant_names(ReportKind::deserialize)
    }

    /// The kind whose stored spelling is `name`; `None` for a name that is no kind of this build.
    pub fn from_name(name: &str) -> Option<ReportKind> {
        Self::names()
            .contains(&name)
            .then(|| serde_json::from_value(Value::String(name.to_owned())).ok())
            .flatten()
    }
}

/// Explicit include and exclude lists of entity IDs (sets, sorted).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ManualSelection {
    /// Entities always included.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    #[schemars(with = "Set<UuidS>")]
    pub include: Set<AnyId>,
    /// Entities always excluded.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    #[schemars(with = "Set<UuidS>")]
    pub exclude: Set<AnyId>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl ManualSelection {
    /// Whether nothing is listed.
    pub fn is_empty(&self) -> bool {
        *self == ManualSelection::default()
    }
}

/// One sort key: a column key and a direction.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SortKey {
    /// The column key.
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// Descending order; default ascending.
    #[serde(default, skip_serializing_if = "is_false")]
    pub descending: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Grouping of report rows.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct GroupSpec {
    /// The group key column.
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// What happens at a group change; default nothing.
    #[serde(rename = "break", default, skip_serializing_if = "is_default")]
    pub break_: GroupBreak,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// What happens at a group change.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "GroupBreak")]
pub enum GroupBreak {
    /// Rows continue.
    #[default]
    None,
    /// A new page.
    NewPage,
    /// A new folio.
    NewFolio,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Continuation numbering of report pages.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ContinuationPolicy")]
pub enum ContinuationPolicy {
    /// 907, 907.1, 907.2 … (the default).
    #[default]
    SubPage,
    /// 907, 908, 909 …
    NextFolio,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// What a block without rows prints.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "EmptyPolicy")]
pub enum EmptyPolicy {
    /// No pages (the default).
    #[default]
    OmitPages,
    /// One page with this text.
    OnePage(#[schemars(with = "MlTextS")] MlText),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Placement of an embedded report block.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct EmbedSpec {
    /// The page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// The area on the page.
    pub rect: Bounds,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

keyed!(PinMapEntry, symbol_cp: u16);
keyed!(SlotOverride, slot: u16);
keyed!(KeptText, slot: u16);

open_enum!(
    PageType,
    Scale,
    ReportSource,
    ReportKind,
    GroupBreak,
    ContinuationPolicy,
    EmptyPolicy,
);
