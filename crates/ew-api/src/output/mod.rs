// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page output: the export job of the session (doc 09 §4; ARCH §6.4, §8.4).
//!
//! **The view.** `view.rs` owns the glue rules that fill `ew_scene::page::PageView` from `Q`, one query
//! family per part of the view. **The layers.** `layers.rs` builds one
//! memoised `page_display_list` family per layer over the parts that layer reads, so a wire edit never rebuilds
//! the title block (the memo oracle and `tests/page_output_memo.rs` hold it).
//!
//! **The job.** [`export_pages_with`] (and the [`Session`] methods [`Session::export_pdf`], [`Session::export_svg`])
//! runs in three phases:
//!
//! 1. on the session's thread, through its memoising `Q`: `page_order`, the page selection, and for every
//!    selected page its memoised layers assembled into a page scene ([`page_scene`]);
//! 2. the page phase on [`ew_export::par_map`] (scoped `std` threads, results by page index):
//!    each page's layers mapped onto its sheet with their symbol instances inlined, the one list every writer draws,
//!    and its image items resolved from the project's asset bytes ([`ExportAssets`]: an SVG asset becomes
//!    vector paths through `ew_scene::images`, a PNG or JPEG image gets its bytes); this phase is not a memoised
//!    query, so reading which assets the project holds here is outside the read rule;
//! 3. the writer: [`ew_export::pdf`] (PDF/A-2b, outline, `/PageLabels`, named destinations, links, subset fonts)
//!    or [`ew_export::svg`] (one `<label>.svg` per page), with the bundled fonts and the project's typeface only
//!    ([`DrawingFonts`], doc 09 §4.8).
//!
//! Serial and parallel runs give the same bytes. The `Session` is not `Send`, so phase 1 of
//! [`Session::export_pdf`] stays on its thread: the layers are memoised in the session's store and a second export
//! after an edit rebuilds only the layers the edit touched.
//!
//! **The export as a job** ([`ExportJob`], `job.rs`). [`Session::export_job`] takes a snapshot
//! (the `World`, the report engine, the asset bytes); [`ExportJob::run`] builds a cold `Q` on the job's own thread and
//! runs the same three phases with a progress report before each page, a checkpoint after each page (`page`), a
//! cancel check before each page of the page phase (`draw`), and checkpoints after the page phase (`drawn`) and the
//! writer (`written`). The phases are one function for both ([`export_pages_with`] runs it without the job's controller), so the job's
//! bytes are the synchronous export's on the same revision. No pool and no memo snapshot in the job.
//!
//! **Metadata** ([`pdf_options`], doc 09 §4.3). Title: the project description, in the project's language. Creator: `ElektraWatt
//! <version>`. Date (FR-OUT-026): the caller's (`SOURCE_DATE_EPOCH` in the CLI), else the model's edited date, else
//! its created date, else 1980-01-01; never the wall clock. Document ID: krilla's hash of the text
//! `ew-pdf/1 <project id> <derivation profile> <date> <pages>[ mono] ew <version> sha256:<digest>` (doc 09 §4.3
//! rule 2: a hash of the export input), `<pages>` being `all` or the selected folio labels joined by `,` and
//! `<digest>` the [`content_digest`] of the pages and the bundled fonts.
//!
//! **The print set** ([`mod@print`]): the same pages placed on a paper ([`ew_render_cpu::PagePlacement`]),
//! stamped when scaled, and written by the same writer; [`PageSelection::Sections`] selects pages by section for both.

// The DXF set's attributes and block names (doc 09 §4.9).
mod dxf_set;
// The drawings for drilling (doc 13 §9.1).
mod drilling;
pub use drilling::{DrillingAsk, DrillingFile, DrillingSurface, drilling_folder, pdf_refusal};
pub use ew_derive::layout::Paper;
mod editing;
mod fields;
// The export as a job.
mod job;
// The devices a placed symbol can join.
pub(crate) mod join;
mod layers;
// Another cabinet for an enclosure, with its card's words (doc 12 §3.1).
mod enclosure_part;
// Properties for layout records and the Surface view rows.
pub(crate) mod layout_edit;
// What a list page prints: its columns, caption, legend and rows of its own (doc 09 §3.8).
mod list_look;
mod navigation;
// What a device is: its natures.
mod natures;
// A potential reasoned for an unnamed wire.
pub(crate) mod navigators;
// A potential changed by what a person types of it, defined where it is not yet.
pub(crate) mod potential_edit;
mod potential_offer;
// The surface view of a panel-layout page.
pub(crate) mod panel;
// The labelled entity list of a preview.
pub(crate) mod preview;
// The print set.
pub mod print;
// `ew diff` and its textconv
mod project_diff;
// The rack and slot editor's view (FR-PLC-028).
pub(crate) mod properties;
mod quiet_texts;
mod rack;
// A valve terminal's parts in its station view (doc 11 §3.2).
mod rack_parts;
// Page rasters and the row exports: their XLSX and CSV presets.
mod raster;
// Why an export, an archive or a workbook was not written, in a window's words.
mod refusal;
pub(crate) use refusal::archive_name_why;
pub use refusal::{
    io_cause, output_refusal, read_cause, rework_refusal, rows_refusal, xlsx_refusal, zip_refusal,
};
pub(crate) mod rows;
// Cylinder sensors as the window offers them (doc 11 §3.4).
mod sensors;
pub use sensors::{SensorConnection, SensorFacts, SensorInputChoice};
// Page digests and the page change status.
mod release_digests;
mod revisions;
// A page's geometry for the router and the layout measures of `ew layout`.
mod route_measures;
// The texts an edit in the window leaves where they stood.
mod held_texts;
// The interruption points of a move to another page, chosen on the pages as they print.
mod move_points;
// The scale a panel page is fitted at.
mod scale_fit;
// The strip editor's gestures.
mod strip_edit;
// Table mode's pure rule, moved down from the view model.
pub mod table_edit;
// The table round trip.
mod table_io;
// What the window's Title block fields form reads of a page.
mod frame_facts;
mod title_block_fields;
// The project's typeface: the font set its texts are shaped and drawn with (doc 09 §4.8).
mod typeface;
// Underlays: placed by an import, drawn by the export job.
mod underlay;
mod view;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

use ew_derive::{PageEntry, PageOrder, PageOrderV, PageTitle, Q, TableView};
use ew_dl::{DisplayList, FontKey};
use ew_export::{PdfError, PdfOptions, PdfPage, SvgError, SvgFace, SvgOptions, par_map};
use ew_render_cpu::FontBytes;
pub use ew_scene::page::PageFinding;
use ew_schema::Section;
use sha2::{Digest, Sha256};

/// The trade the place browser files a function category or part group under, from the category table (doc 07 §5).
pub use ew_rds::category_trade;

pub(crate) use editing::wires_of;
pub use editing::{
    CatalogueSymbol, CatalogueTemplateFn, ComesIn, Conductor, Differs, DriveGhost, DriveKind, DriveMade,
    DriveOffer, DrivePosition, GhostSymbol, Infeed, InfeedPlace, JunctionWire, PageTables, PlaceCatalogue,
    PlacedBy, ShapeCp, SlotCell, SymbolShape, TableBox, TableConnection, TableCp, TableEnd, TableItem,
    TableJunction, TablePotential, TableRep, TableStructureBox, TerminalLevel, address_copy, exchange_map,
    ip_direction_word, page_type_takes, pneumatic_piece_shape,
};
/// What a name says of a conductor (doc 08 §14.6 rule 7), which the form Incoming supply fills its rows by, the
/// voltage a pin's name states, and whether a potential of one type takes a point of another.
pub use ew_derive::{conductor_of_name, role_compatible, stated_voltage};
/// The style a text without one prints with (`text.normal`): a free text's Style row names it.
pub use ew_text::DEFAULT_STYLE_KEY;
// A valve port's side of EW-FL-012, which the page tables and symbol shapes carry for autoconnect.
pub use editing::starter_piece_symbol;
pub(crate) use editing::{
    starter_fndef_by_key, starter_fndef_key, starter_function, starter_function_keywords,
    starter_function_name, starter_piece_fndefs, starter_pinned_fndefs, starter_symbol_name,
};
pub use enclosure_part::EnclosurePartPlan;
pub use ew_derive::ValvePort;
/// The one text of a length in millimetres (`ew_derive::text`), which the shell's lengths read, and the one a sheet's
/// row shows (`mm_sheet`).
pub use ew_derive::text::{in_languages, mm_sheet, mm_with_unit, mm_words, profile_colour_words};
pub use ew_export::{
    DXF_SET_EXTENSIONS, DxfFile, DxfLayers, Parallelism, PdfDate, PdfReport, SvgFile, dxf_file_name,
    svg_file_name,
};
pub use ew_ids::Id;
pub use ew_mltext::LangTag;
pub use ew_scene::embedded::COVER_ROWS;
pub use ew_schema::Page;
pub use fields::{
    Category, EditRoute, FieldNode, FieldReadOnly, FieldType, Form, InputError, ParsedInput,
    STANDARD_EDITORS, catalogue_kinds, edit_offered, field_catalogue, field_catalogue_for, form_place,
    format_field_value, json_words, place_reasons, typed_reader,
};
pub(crate) use fields::{FieldSpec, asked, asked_of_a_file, csa_reads_two_ways, library_fields};
pub use fields::{given_csa, two_readings};
pub use job::{DxfExportJob, ExportJob, PrintSetJob};
pub use layers::{
    CarriersLayer, FeaturesLayer, FrameLayer, LabelsLayer, PageKnockoutsOf, PageLayer, PlacementsLayer,
    SurfaceLayer, SymbolsLayer, TablesLayer, WiresLayer, new_project_text_style_table, page_kind, page_layer,
    page_scene, page_view, text_style_table,
};
pub(crate) use layout_edit::LayoutPartOffer;
pub use layout_edit::{
    DoorJudgement, GlandSnap, LayoutEdit, LayoutEditError, SurfaceOffer, TypedRefusal, corner_choice_words,
    hinge_choice_words, read_degrees, read_metres, read_mm, realised_part_choice_words,
};
pub use navigation::{
    CellLabel, GotoError, LinkTarget, PageCells, PageCp, PageListTable, PageRow, page_kind_name,
};
pub use panel::GlandDiagnostics;
pub use scale_fit::fitting_scale;
// The panel tables and the pure items of `ew_derive::layout` the layout tool runs, so that
// `ew-viewmodel` keeps its one dependency.
pub use editing::{
    BusSymbolShape, CatalogueAccessory, CatalogueInterface, CataloguePart, CataloguePlc, PartBusSymbol,
    PlcGroup, bus_port_symbol_key, part_interfaces,
};
pub use ew_derive::layout::{
    FaceThing, Fit, Held, Profile, Quarter, RailExtent, RailItem, Resolution, SnapError, SnapMode, ThingKind,
    ThingRecord, brackets, end_gap, fits_rail, min_gap, resolve, start_gap,
};
/// The words of things on a face counted by their kinds ("4 devices, 3 cable glands", doc 12-3d §12.6).
pub use ew_derive::text::things_words;
/// The round trip's reader: a workbook or CSV read back as header and cell texts.
pub use ew_import_catalog::sheet;
pub use ew_reports::CellType;
/// The table writers of `ew-reports` the row exports name: the CSV presets and their options, the
/// table model, the workbook's metadata and writer.
pub use ew_reports::csv::{CsvOptions, LineEnd, Preset, restyle, table_csv};
pub use ew_reports::table::{Table, TableCell, TableColumn, TableRow};
pub use ew_reports::xlsx::{WorkbookMeta, base_text, xlsx};
pub use ew_scene::forms::SheetMap;
pub use ew_scene::page::SlotTextBox;
pub use ew_scene::panel::LabelShow;
pub(crate) use held_texts::WindowTexts;
pub use held_texts::{pins_on_one_point, said_after_any_edit, takes_cores};
pub(crate) use move_points::MovedPages;
pub use natures::Natures;
pub use navigators::{
    AIR_LACK, Drawable, EARTH_CONNECTION, FIX_ALL, HighlightTarget, LibraryCopyDetail, MacroDetail,
    MacroThumbnail, MacroVariable, NOT_DRAWN, NaturalKey, NavColumn, NavKind, NavNode, NavRole, NavTable,
    StructureNodeRow, Uuid, air_opening_columns, names_subject, nav_natural_key, navigator_columns,
    node_code, tokens as nav_tokens, v5,
};
pub use panel::{
    LEGEND_COLUMNS, LegendOffer, PanelAxis, PanelBlock, PanelCarrier, PanelFeature, PanelPlacement,
    PanelTables, UnplacedDevice, surface_of_page, thing_uuid,
};
pub use potential_edit::{DefineAt, WireLook};
pub use potential_offer::PotentialOffer;
pub use preview::PreviewEntity;
pub use project_diff::textconv;
pub use properties::{
    CABLE_SOURCE_ROW, CompanyColour, DeviceMedia, FindingChip, PropRow, PropertySheet, Provenance, RowAction,
    RowLabel, RowLink, RowValue, SelectionWords, SheetHeader, SheetSection, SheetWhat, SourceLink,
    UNNUMBERED_WIRE, WireColours, WireEnd,
};
pub(crate) use rack::card_pins;
pub use rack::{
    CardPins, FluidMenu, PlcOffer, RackCell, RackChannel, RackCount, RackPosition, RackRow, RackView,
    SolenoidSeat, StationDevice, StationDraw, TerminalKind, TerminalPlug, TerminalSeat, ValveSolenoid,
    gives_text,
};
pub use rack_parts::{PartsChange, RackPart};
pub use raster::{DEFAULT_DPI, DPI_RANGE, sheet_image};
pub(crate) use release_digests::Provider;
pub use revisions::{
    PAGE_DIGEST_RECIPE, PageDigest, changed_now, changed_pages, last_changed_in, page_digest, page_digests,
};
pub use route_measures::{
    Landing, LayoutBends, LayoutCrossing, LayoutError, LayoutJunction, LayoutPair, LayoutParts, LayoutTexts,
    LayoutThrough, LayoutTouch, PageLayout, Relocated,
};
pub use rows::{
    ListFormat, RowExport, RowsCsv, RowsError, RowsFormat, RowsOutput, block_kind, cover_page_info,
    find_block, kind_has_rows, list_output, page_report_kinds, profile_table_place, report_block_has_no_rows,
    report_folios, report_kinds, row_export, row_output, sql_table, unlisted_devices, with_base_digest,
    workbook_dump,
};
// The table round trip.
/// The names of the starter content that the shell refers to, re-exported so that it names them without naming
/// `ew-schema`.
pub use ew_schema::starter::{self, A3_GRID_FRAME, COVER_FRAME, GRID_FRAME, NOGRID_FRAME, TITLE_BLOCK};
pub use frame_facts::{FrameAxis, FrameCell, FrameFacts, SheetLine, SheetRect};
pub use list_look::{ListColumn, ListLook};
pub use strip_edit::{
    ACCESSORY_KINDS, AccessoryPartChoice, BridgeRow, GoesOn, NEW_STRIP, StripCell, StripEdit, StripEditError,
    StripTarget, accessory_kind_word, accessory_kind_words, accessory_none_text, accessory_part_kinds,
};
pub(crate) use strip_edit::{accessory_carriers, said_as};
pub use table_io::{
    CellOutcome, ImportCell, ImportTableOptions, TableApplyError, TableError, TableImport, TableImportError,
    column_heading, guard_table_read,
};
pub use title_block_fields::{
    NoticeFit, OwnField, OwnFieldValues, TitleBlockFacts, notice_cut_text, notice_fit_json,
    notice_overflows_json, typed_own_values,
};
pub use typeface::{DrawingFonts, ProjectFonts, ProjectFontsQ, TypefaceState, font_files, fonts};
pub use underlay::{UNDERLAY_IMPORTER, UnderlaySource, underlay_cache_dir};
pub use view::{
    FrameForms, PageConnectionsOf, PageEmbeddedOf, PageFrameOf, PageSlotsOf, PageTableOf, SHIPPED_FORMS,
    page_closed_ports, page_destination, page_items, page_plug_notes, page_uuid, page_valve_cells,
    page_valve_glyphs,
};

pub(crate) use panel::{LegendOfferOf, PageSurfaceView, ShapedText};
pub(crate) use properties::folio_of;
pub(crate) use view::pin_reach;
pub(crate) use view::{
    CpTargetsByPage, GeneratedCoverOf, PageBindingsOf, PageCpTargetsOf, PageGridOf, PageRepsOf, cut_in_style,
    new_page_map,
};

use crate::Session;

/// The rectangle (page coordinates, nm) of the wire colour and size table on the cover page `cover_id`: the largest
/// clear rectangle of the form's drawing area beside and below the form's cells and rectangles, `h / (COVER_ROWS + 1)`
/// kept free at the bottom for the cover note. A cover form is a person's own as well as the shipped one, its cells
/// anywhere, so the clear room is searched for rather than assumed. `None` when the page has no form or the form
/// leaves no room: the table then goes on a page of its own.
pub fn cover_table_rect(q: &ew_derive::Q, cover_id: Id<Page>) -> Option<[[i64; 2]; 2]> {
    let frame = q.get::<PageFrameOf>(ew_derive::PageRef::Drawn(cover_id));
    let f = frame.as_ref().as_ref()?;
    let da = ew_scene::forms::FrameGeometry::of(&f.form, f.title_block.as_deref()).map_or_else(
        || {
            let map = ew_scene::forms::SheetMap::of(&f.form);
            let tb_h = f.title_block.as_ref().map_or(0, |tb| tb.sheet.height.0);
            ew_units::Rect::from_points(
                map.unapply(ew_units::Pt2::ORIGIN),
                map.unapply(ew_units::Pt2::new(
                    f.form.sheet.width,
                    ew_units::Nm((f.form.sheet.height.0 - tb_h).max(0)),
                )),
            )
        },
        |g| g.drawing_area,
    );
    let (w, h) = (da.width().0, da.height().0);
    if w <= 0 || h <= 0 {
        return None;
    }
    let pad = (w.min(h) / 40)
        .clamp(1_000_000, 5_000_000)
        .min(w / 10)
        .min(h / 10);
    let bottom_pad = (h / (COVER_ROWS + 1)).max(pad).min(h / 5);
    let avail = [
        da.min().x.0 + pad,
        da.min().y.0 + pad,
        da.max().x.0 - pad,
        da.max().y.0 - bottom_pad,
    ];
    let (aw, ah) = (avail[2] - avail[0], avail[3] - avail[1]);
    if aw <= 0 || ah <= 0 {
        return None;
    }
    let gap = (w.min(h) / 60).clamp(500_000, 3_000_000);
    let rect_bounds = f.form.graphics.iter().filter_map(|p| match p {
        ew_schema::Primitive::Rect(r) => Some(r.rect.0),
        _ => None,
    });
    let mut candidates = vec![avail];
    for ob in f.form.cells.iter().map(|c| c.rect.0).chain(rect_bounds) {
        let o = [
            (ob.min().x.0 - gap).max(avail[0]),
            (ob.min().y.0 - gap).max(avail[1]),
            (ob.max().x.0 + gap).min(avail[2]),
            (ob.max().y.0 + gap).min(avail[3]),
        ];
        if o[0] >= o[2] || o[1] >= o[3] {
            continue;
        }
        let mut next = Vec::new();
        for c in candidates {
            if o[2] <= c[0] || o[0] >= c[2] || o[3] <= c[1] || o[1] >= c[3] {
                next.push(c);
            } else {
                for piece in [
                    [c[0], c[1], o[0], c[3]],
                    [o[2], c[1], c[2], c[3]],
                    [c[0], c[1], c[2], o[1]],
                    [c[0], o[3], c[2], c[3]],
                ] {
                    if piece[2] - piece[0] >= aw / 4 && piece[3] - piece[1] >= ah / 4 {
                        next.push(piece);
                    }
                }
            }
        }
        candidates = next
            .iter()
            .enumerate()
            .filter(|&(i, a)| {
                !next.iter().enumerate().any(|(j, b)| {
                    i != j
                        && b[0] <= a[0]
                        && b[1] <= a[1]
                        && b[2] >= a[2]
                        && b[3] >= a[3]
                        && (a != b || j < i)
                })
            })
            .map(|(_, a)| *a)
            .collect();
    }
    let best = candidates
        .into_iter()
        .max_by_key(|r| i128::from(r[2] - r[0]) * i128::from(r[3] - r[1]))?;
    Some([[best[0], best[1]], [best[2], best[3]]])
}

/// A multi-language member of a colour or size profile (`{"en": "…", "nl": "…"}`) in the language `lang`, read as the
/// wire colour and size table prints it ([`ew_derive::text_in`]); empty when it is absent or malformed.
pub fn profile_text(value: &serde_json::Value, lang: Option<&LangTag>) -> String {
    let text: ew_mltext::MlText = serde_json::from_value(value.clone()).unwrap_or_default();
    ew_derive::text_in(&text, lang).to_owned()
}

/// Why an export did not complete: [`Display`](fmt::Display) is the command line's English, [`output_refusal`] the
/// words a window says in its language.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OutputError {
    /// The page selection names a folio that is not in the page order, a range that runs backwards, or nothing.
    Selection(SelectionError),
    /// The PDF writer refused the pages.
    Pdf(PdfError),
    /// The SVG writer refused the pages.
    Svg(SvgError),
    /// A page could not be rasterised (a sheet without size at the resolution, a font that is not bundled).
    Raster(String),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OutputError::Selection(m) => write!(f, "page selection: {m}"),
            OutputError::Pdf(e) => write!(f, "PDF: {e}"),
            OutputError::Svg(e) => write!(f, "SVG: {e}"),
            OutputError::Raster(m) => write!(f, "PNG: {m}"),
        }
    }
}

impl std::error::Error for OutputError {}

/// Why the pages of an export could not be chosen ([`OutputError::Selection`]): a folio by its label, a section by its
/// number, as they were typed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SelectionError {
    /// A `--pages` text with an empty item: the text.
    EmptyItem(String),
    /// A `--sections` text with an empty item: the text.
    EmptySection(String),
    /// A number no section has: the number, and the numbers of the sections there are.
    NoSection {
        /// The number as typed.
        number: String,
        /// The sections' numbers, ascending.
        known: Vec<String>,
    },
    /// A range that runs backwards in the page order.
    Backwards(String),
    /// The folio of a report page that is not printed because the report has no rows yet.
    NoRows(String),
    /// The folio of a divider that is not printed: its section holds no page that prints yet.
    DividerPlace {
        /// The divider's folio.
        folio: String,
        /// Its section's number.
        section: String,
    },
    /// An item that is no folio label and no range of two.
    NotAFolio(String),
    /// A range that splits into two folio labels in more than one way.
    Ambiguous(String),
    /// A folio label no page has (one page asked for by its label).
    UnknownFolio(String),
    /// The selection holds no page.
    NoPages,
    /// Two folios that would be written to one file: the first, the second and the file's name.
    SameFile {
        /// The first folio in page order.
        first: String,
        /// The second.
        second: String,
        /// The file both would be written to.
        file: String,
    },
    /// The export was cancelled; only a job's controller cancels, and its callers take the cancel apart.
    Cancelled,
}

impl fmt::Display for SelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SelectionError::EmptyItem(spec) => {
                write!(
                    f,
                    "`{spec}` has an empty item (folio labels and ranges separated by `,`)"
                )
            }
            SelectionError::EmptySection(spec) => {
                write!(f, "`{spec}` has an empty item (section numbers separated by `,`)")
            }
            SelectionError::NoSection { number, known } if known.is_empty() => {
                write!(f, "no section `{number}` (the project has no sections)")
            }
            SelectionError::NoSection { number, known } => {
                write!(f, "no section `{number}` (the sections are {})", known.join(", "))
            }
            SelectionError::Backwards(item) => {
                write!(f, "the range `{item}` runs backwards in the page order")
            }
            SelectionError::NoRows(item) => {
                write!(f, "{item} is not printed because the report has no rows yet")
            }
            SelectionError::DividerPlace { folio, section } => write!(
                f,
                "{folio} is not printed because section {section} has no printed pages yet"
            ),
            SelectionError::NotAFolio(item) => {
                write!(f, "`{item}` is no folio label and no range of two folio labels")
            }
            SelectionError::Ambiguous(item) => write!(f, "the range `{item}` is ambiguous"),
            SelectionError::UnknownFolio(folio) => write!(f, "the page order has no folio `{folio}`"),
            SelectionError::NoPages => f.write_str("the export has no pages"),
            SelectionError::SameFile { first, second, file } => write!(
                f,
                "folios `{first}` and `{second}` would both be written to `{file}`; export them in separate runs \
                 (`--pages`)"
            ),
            SelectionError::Cancelled => f.write_str("the export was cancelled"),
        }
    }
}

/// Which pages of the page order an export writes (`--pages`, `--sections`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum PageSelection {
    /// Every page of the page order.
    #[default]
    All,
    /// The listed items in page order, each page once: an item is a folio label ("101", "2.1") or a range
    /// `<first>-<last>` of two folio labels, every page from the first to the last in page order.
    Folios(Vec<String>),
    /// The pages of each named section (by its number, `1`) in page order, its divider included, each page once.
    Sections(Vec<String>),
}

impl PageSelection {
    /// The selection of a `--pages` text: items separated by `,` (see [`PageSelection::Folios`]).
    ///
    /// # Errors
    ///
    /// [`OutputError::Selection`] for an empty text or an empty item.
    pub fn parse(spec: &str) -> Result<PageSelection, OutputError> {
        let items: Vec<String> = spec.split(',').map(|s| s.trim().to_owned()).collect();
        if items.iter().any(String::is_empty) {
            return Err(OutputError::Selection(SelectionError::EmptyItem(spec.to_owned())));
        }
        Ok(PageSelection::Folios(items))
    }

    /// The selection of a `--sections` text: section numbers separated by `,` (see [`PageSelection::Sections`]).
    ///
    /// # Errors
    ///
    /// [`OutputError::Selection`] for an empty text or an empty item.
    pub fn parse_sections(spec: &str) -> Result<PageSelection, OutputError> {
        let items: Vec<String> = spec.split(',').map(|s| s.trim().to_owned()).collect();
        if items.iter().any(String::is_empty) {
            return Err(OutputError::Selection(SelectionError::EmptySection(
                spec.to_owned(),
            )));
        }
        Ok(PageSelection::Sections(items))
    }

    /// The positions in `order` the selection names, ascending and unique; `sections` are the project's sections
    /// ([`Q::sections`]), which [`PageSelection::Sections`] names by number.
    ///
    /// # Errors
    ///
    /// [`OutputError::Selection`] when an item names no folio, a range runs backwards or is ambiguous, or a section
    /// number names no section.
    pub fn resolve(
        &self,
        order: &PageOrderV,
        sections: TableView<'_, Section>,
    ) -> Result<Vec<usize>, OutputError> {
        match self {
            PageSelection::All => Ok((0..order.entries.len()).collect()),
            PageSelection::Folios(items) => resolve_folios(order, sections, items),
            PageSelection::Sections(numbers) => resolve_sections(order, sections, numbers),
        }
    }
}

/// The positions of the pages of the named sections, in page order: refused with "no section `<n>` (the sections
/// are <numbers>)" for a number no section has.
fn resolve_sections(
    order: &PageOrderV,
    sections: TableView<'_, Section>,
    numbers: &[String],
) -> Result<Vec<usize>, OutputError> {
    let all: Vec<(ew_ids::Id<Section>, u16)> = sections.iter().map(|(id, s)| (id, s.number)).collect();
    let mut wanted = std::collections::BTreeSet::new();
    for n in numbers {
        let ids: Vec<ew_ids::Id<Section>> = all
            .iter()
            .filter(|(_, number)| number.to_string() == *n)
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            let mut known: Vec<u16> = all.iter().map(|(_, number)| *number).collect();
            known.sort_unstable();
            known.dedup();
            return Err(OutputError::Selection(SelectionError::NoSection {
                number: n.clone(),
                known: known.iter().map(u16::to_string).collect(),
            }));
        }
        wanted.extend(ids);
    }
    Ok(order
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.section.is_some_and(|s| wanted.contains(&s)))
        .map(|(i, _)| i)
        .collect())
}

/// The positions of [`PageSelection::Folios`]' items, ascending and unique.
fn resolve_folios(
    order: &PageOrderV,
    sections: TableView<'_, Section>,
    items: &[String],
) -> Result<Vec<usize>, OutputError> {
    let at = |label: &str| order.entries.iter().position(|e| e.folio == label);
    let mut picked = std::collections::BTreeSet::new();
    for item in items {
        if let Some(i) = at(item) {
            picked.insert(i);
            continue;
        }
        // A range: the one split at a `-` whose both sides are folio labels (labels may contain `-`).
        let splits: Vec<(usize, usize)> = item
            .match_indices('-')
            .filter_map(|(k, _)| Some((at(&item[..k])?, at(&item[k + 1..])?)))
            .collect();
        match splits.as_slice() {
            [(a, b)] if a <= b => picked.extend(*a..=*b),
            [(_, _)] => {
                return Err(OutputError::Selection(SelectionError::Backwards(item.clone())));
            }
            [] => {
                // A place: a block's without rows, or a divider's whose section holds nothing that prints.
                let place = order.places.iter().find(|e| e.folio == *item).map(|e| e.page);
                return Err(OutputError::Selection(match place {
                    Some(ew_derive::PageRef::Divider(s)) => SelectionError::DividerPlace {
                        folio: item.clone(),
                        section: sections.get(s).map_or_else(String::new, |s| s.number.to_string()),
                    },
                    Some(_) => SelectionError::NoRows(item.clone()),
                    None => SelectionError::NotAFolio(item.clone()),
                }));
            }
            _ => return Err(OutputError::Selection(SelectionError::Ambiguous(item.clone()))),
        }
    }
    Ok(picked.into_iter().collect())
}

/// What an export writes, beyond the pages.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExportOptions {
    /// The pages.
    pub pages: PageSelection,
    /// The threads of the page phase; changes speed only, never bytes.
    pub parallelism: Parallelism,
    /// Draw in black and grey (FR-OUT-011).
    pub monochrome: bool,
    /// The creation date (the release context, a scheme date or `SOURCE_DATE_EPOCH`); `None`: the model's.
    pub date: Option<PdfDate>,
    /// Draw the pages' underlays under them (FR-IMP-030): the window's canvas always, an export only when the user
    /// prints underlays.
    pub underlays: bool,
    /// Draw the screen-only layer too (the window's canvas): on a door's page the plate faint behind it (doc 12 §3.8).
    /// A selection of the one folio of a report block's place then draws the place, as the window shows it. Only the
    /// window sets it (its canvas, the preview of Arrange and route, the preview of Report block…); an export or a print
    /// never does, so none holds a place.
    pub screen: bool,
}

/// The asset bytes an export draws its image items with, by SHA-256: a snapshot of the project's asset
/// store, taken by the [`Session`] export methods. A [`Q`] holds no asset bytes: the free functions
/// [`export_pages_with`], [`export_pdf_with`] and [`export_svg_with`] draw no image with [`ExportAssets::default`].
#[derive(Clone, Default)]
pub struct ExportAssets {
    bytes: BTreeMap<[u8; 32], Arc<[u8]>>,
}

impl ExportAssets {
    /// The bytes of every asset the model holds.
    pub fn of(model: &ew_model::Model) -> ExportAssets {
        ExportAssets {
            bytes: model
                .assets()
                .map(|a| (a.sha256().0, Arc::clone(a.bytes())))
                .collect(),
        }
    }

    /// The bytes of the asset with this hash, if held.
    pub fn get(&self, sha256: &[u8; 32]) -> Option<Arc<[u8]>> {
        self.bytes.get(sha256).cloned()
    }
}

impl fmt::Debug for ExportAssets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExportAssets")
            .field("assets", &self.bytes.len())
            .finish()
    }
}

/// A page finding with the folio it was found on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageFindingAt {
    /// The folio label.
    pub folio: String,
    /// The finding.
    pub finding: PageFinding,
}

/// What `findings` are, for a command line: "15 page findings: 15 empty fields in a frame or title block", the kinds
/// in the order they first occur; `None` for no findings.
pub fn page_findings_summary(findings: &[PageFindingAt]) -> Option<String> {
    if findings.is_empty() {
        return None;
    }
    use ew_scene::forms::FormFinding as F;
    use ew_scene::table::TableFinding as T;
    let mut kinds: Vec<((&str, &str), usize)> = Vec::new();
    for f in findings {
        let kind = match &f.finding {
            PageFinding::Form(F::Binding {
                finding: ew_scene::forms::BindingFinding::UnsupportedFilter { .. },
                ..
            }) => (
                "field with a filter this version does not apply",
                "fields with a filter this version does not apply",
            ),
            PageFinding::Form(F::Binding { .. }) => (
                "empty field in a frame or title block",
                "empty fields in a frame or title block",
            ),
            PageFinding::Form(F::TitleBlockMissing) => ("missing title block", "missing title blocks"),
            PageFinding::Form(F::UnknownAlign { .. }) => {
                ("unknown text alignment", "unknown text alignments")
            }
            PageFinding::Form(F::UnknownStyle { .. })
            | PageFinding::UnknownStyle { .. }
            | PageFinding::UnknownSlotStyle { .. } => ("unknown text style", "unknown text styles"),
            PageFinding::Form(F::MissingGlyphs { .. })
            | PageFinding::MissingGlyphs { .. }
            | PageFinding::Table(T::MissingGlyphs { .. }) => (
                "text with characters the fonts lack",
                "texts with characters the fonts lack",
            ),
            PageFinding::Form(F::Overflow { .. }) | PageFinding::Table(T::Overflow { .. }) => {
                ("text too long for its cell", "texts too long for their cells")
            }
            PageFinding::Table(T::TooManyRows { .. }) => {
                ("table with more rows than fit", "tables with more rows than fit")
            }
            PageFinding::MissingSymbol { .. } => (
                "symbol not drawn for want of its copy",
                "symbols not drawn for want of their copy",
            ),
            PageFinding::UnresolvedEnd { .. } => ("unresolved wire end", "unresolved wire ends"),
            PageFinding::ConflictingLinks { .. } => {
                ("text with conflicting links", "texts with conflicting links")
            }
            PageFinding::Image(_) => ("image not drawn", "images not drawn"),
            PageFinding::DrawnWhole => (
                "page with shapes a DXF cannot clip or make transparent, drawn whole and opaque",
                "pages with shapes a DXF cannot clip or make transparent, drawn whole and opaque",
            ),
        };
        match kinds.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((kind, 1)),
        }
    }
    let what: Vec<String> = kinds
        .iter()
        .map(|((one, many), n)| format!("{n} {}", if *n == 1 { one } else { many }))
        .collect();
    let noun = if findings.len() == 1 {
        "finding"
    } else {
        "findings"
    };
    // A text a cell cut with an ellipsis prints shortened: each is named, as its cell printed it whole (a title block's
    // label first), with the pages it was cut on.
    let mut cut: Vec<(&str, usize)> = Vec::new();
    for f in findings {
        if let PageFinding::Form(F::Overflow {
            text,
            kind: ew_scene::forms::OverflowKind::Truncated,
            ..
        }) = &f.finding
        {
            match cut.iter_mut().find(|(t, _)| *t == text.as_str()) {
                Some((_, n)) => *n += 1,
                None => cut.push((text, 1)),
            }
        }
    }
    let cut: Vec<String> = (cut.iter())
        .map(|(text, n)| format!("\"{text}\" ({n} {})", if *n == 1 { "page" } else { "pages" }))
        .collect();
    let shortened = if cut.is_empty() {
        String::new()
    } else {
        format!("; printed shortened with \"…\": {}", cut.join(", "))
    };
    Some(format!(
        "{} page {noun}: {}{shortened}",
        findings.len(),
        what.join(", ")
    ))
}

/// The pages of an export, ready for a writer.
#[derive(Clone, PartialEq, Debug)]
pub struct ExportPages {
    /// One sheet display list per selected page, in page order.
    pub pages: Vec<PdfPage>,
    /// The PDF options of this export ([`pdf_options`]).
    pub options: PdfOptions,
    /// The findings of the page scenes, in page order.
    pub findings: Vec<PageFindingAt>,
    /// The drawing pages and the section divider pages among them; the rest are report pages.
    pub kinds: PageKinds,
}

/// How many pages of an export are drawing pages and section divider pages; the rest are generated report pages
/// (the export toast names its pages by kind).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PageKinds {
    /// The authored pages.
    pub drawing: usize,
    /// The divider pages of sections.
    pub dividers: usize,
}

impl PageKinds {
    /// The kinds of the pages `entries`.
    fn of<'a>(entries: impl Iterator<Item = &'a PageEntry> + Clone) -> PageKinds {
        let count = |divider: bool| {
            entries
                .clone()
                .filter(|e| match e.page {
                    ew_derive::PageRef::Drawn(_) => !divider,
                    ew_derive::PageRef::Divider(_) => divider,
                    _ => false,
                })
                .count()
        };
        PageKinds {
            drawing: count(false),
            dividers: count(true),
        }
    }
}

/// A written PDF.
#[derive(Clone, PartialEq, Debug)]
pub struct PdfExport {
    /// The file.
    pub bytes: Vec<u8>,
    /// The writer's report.
    pub report: PdfReport,
    /// The number of pages.
    pub pages: usize,
    /// The findings of the page scenes.
    pub findings: Vec<PageFindingAt>,
    /// The drawing pages and the section divider pages among them.
    pub kinds: PageKinds,
}

/// A written SVG set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SvgExport {
    /// One file per page, in page order.
    pub files: Vec<SvgFile>,
    /// The writer's report.
    pub report: ew_export::SvgReport,
    /// The findings of the page scenes.
    pub findings: Vec<PageFindingAt>,
}

/// A written DXF set (doc 09 §4.4, §4.9).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DxfExport {
    /// One file per page, in page order.
    pub files: Vec<ew_export::DxfFile>,
    /// The picture files the pages name, to be written beside them.
    pub pictures: Vec<ew_export::DxfPicture>,
    /// The findings of the page scenes, the images that cannot be drawn, and the pages with shapes drawn whole
    /// ([`PageFinding::DrawnWhole`]).
    pub findings: Vec<PageFindingAt>,
    /// The drawing pages and the section divider pages among them.
    pub kinds: PageKinds,
}

/// The DXF set of an export over `q` (doc 09 §4.4, §4.9, FR-OUT-015): one AutoCAD 2010 file per selected page from its
/// exported layers on the sheet, symbol instances kept for the writer's blocks, a representation's texts as the
/// attributes of its insert ([`dxf_set`]), the images resolved as for the PDF (an SVG as paths, a PNG or JPEG with its
/// bytes, one that cannot be drawn a finding), the layers named by `layers`, the hyperlinks to `.dwg` files with
/// `dwg_links`.
///
/// # Errors
///
/// [`OutputError::Selection`] for a selection the page order does not have, or two folios of one file name.
pub fn export_dxf_with(
    q: &Q,
    options: &ExportOptions,
    layers: &ew_export::DxfLayers,
    dwg_links: bool,
    assets: &ExportAssets,
) -> Result<DxfExport, OutputError> {
    let order = q.get::<PageOrder>(());
    let picked = options.pages.resolve(&order, q.sections())?;
    if picked.is_empty() {
        return Err(OutputError::Selection(SelectionError::NoPages));
    }
    raster::refuse_same_file_names(
        picked.iter().map(|&i| order.entries[i].folio.as_str()),
        ew_export::dxf_file_name,
    )?;
    let mut sheets = Vec::with_capacity(picked.len());
    let mut findings = Vec::new();
    let mut symbol_names = BTreeMap::new();
    let language = ew_derive::print_language(q);
    let mut decodes: BTreeMap<[u8; 32], bool> = BTreeMap::new();
    for &i in &picked {
        let entry = &order.entries[i];
        let scene = page_scene(q, entry);
        findings.extend(scene.findings.iter().map(|f| PageFindingAt {
            folio: entry.folio.clone(),
            finding: f.clone(),
        }));
        // The texts that are the attributes of the inserts, taken out of the labels layer.
        let (labels, attributes) = match entry.page {
            ew_derive::PageRef::Drawn(page) => {
                let view = page_view(q, entry);
                let quiet = q.get::<ew_derive::QuietSlotsOf>(page);
                dxf_set::symbol_names(&view, language.as_ref(), &mut symbol_names);
                let labels = page_layer(q, entry.page, ew_dl::Layer::Labels);
                let (kept, attributes) =
                    dxf_set::split_attributes(&view, &labels.printed, &labels.list, &quiet);
                (Some(kept), attributes)
            }
            _ => (None, BTreeMap::new()),
        };
        let mut lists: Vec<(ew_dl::Layer, DisplayList)> = Vec::new();
        if let ew_derive::PageRef::Drawn(page) = entry.page
            && options.underlays
        {
            let list = underlay::underlay_list(q, page, assets);
            lists.push((ew_dl::Layer::Underlay, scene.map.apply_display_list(&list, None)));
        }
        lists.extend(
            scene
                .layers
                .iter()
                .filter(|(l, _)| l.is_exported())
                .map(|(l, list)| {
                    let list = match (&labels, l) {
                        (Some(kept), ew_dl::Layer::Labels) => kept,
                        _ => &**list,
                    };
                    (*l, scene.map.apply_display_list(list, None))
                }),
        );
        // The images, as the PDF's page phase resolves them: no silent loss.
        let mut issues = Vec::new();
        for (_, list) in &mut lists {
            let (resolved, report) = ew_scene::images::resolve_images(list, &|sha| assets.get(sha));
            *list = resolved;
            issues.extend(report.issues);
            undecodable_rasters(&mut list.items, &mut decodes, &mut issues);
        }
        findings.extend(image_findings(&entry.folio, issues));
        if lists.iter().any(|(_, l)| ew_export::draws_whole(&l.items)) {
            findings.push(PageFindingAt {
                folio: entry.folio.clone(),
                finding: PageFinding::DrawnWhole,
            });
        }
        let attributes = attributes
            .into_iter()
            .map(|(e, lines)| {
                let items = lines.iter().map(|a| a.line.clone()).collect();
                let on_sheet = scene.map.apply_display_list(&DisplayList { items }, None);
                let lines = lines
                    .into_iter()
                    .zip(on_sheet.items)
                    .map(|(a, line)| ew_export::DxfAttribute { line, ..a })
                    .collect();
                (e, lines)
            })
            .collect();
        sheets.push(ew_export::DxfSheet {
            label: entry.folio.clone(),
            width: scene.sheet_width,
            height: scene.sheet_height,
            destination: page_destination(entry.page),
            layers: lists,
            geometry: scene.geometry.clone(),
            scale_ppb: scene.map.scale_ppb,
            attributes,
        });
    }
    let dxf_options = ew_export::DxfOptions {
        layers: layers.clone(),
        faces: dxf_faces(q),
        symbol_names,
        dwg_links,
    };
    let set = ew_export::dxf(&sheets, &dxf_options);
    Ok(DxfExport {
        files: set.files,
        pictures: set.pictures,
        findings,
        kinds: PageKinds::of(picked.iter().map(|&i| &order.entries[i])),
    })
}

/// The bundled font faces as the writers read them (`ew_text::bundled()`); with the project's typeface they are the
/// [`DrawingFonts`]. The window's own type is drawn with these.
pub fn font_bytes() -> &'static BTreeMap<FontKey, FontBytes> {
    static FONTS: OnceLock<BTreeMap<FontKey, FontBytes>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let set = ew_text::bundled();
        set.faces()
            .filter_map(|f| {
                let data = set.face_data(f.key)?;
                Some((
                    f.key,
                    FontBytes {
                        data: Arc::from(data),
                        index: u32::from(f.key.face_index),
                    },
                ))
            })
            .collect()
    })
}

/// The SVG options of an export with the font set `fonts` (the project's, [`fonts`]): its faces by family, weight and
/// style, each with its font file ([`DrawingFonts`]) so that every page embeds the subsets of the faces it draws.
pub fn svg_options(fonts: &ew_text::FontSet, monochrome: bool) -> SvgOptions {
    use ew_render_cpu::FontResolver as _;
    SvgOptions {
        monochrome,
        faces: fonts
            .faces()
            .map(|f| {
                (
                    f.key,
                    SvgFace {
                        family: f.family_name.clone(),
                        weight: f.weight.value(),
                        italic: f.italic,
                        // A face of a collection file is named only: the subsetter takes single-face files.
                        data: DrawingFonts
                            .font(f.key)
                            .filter(|b| b.index == 0)
                            .map(|b| Arc::clone(&b.data)),
                    },
                )
            })
            .collect(),
    }
}

/// The text style of each face of the project's font set as a DXF names it (doc 09 §4.8): its family, its weight, its
/// font file (the typeface's own name; a bundled face's `<Family>-<Regular|Bold>.ttf`), its cap height, and its bytes
/// for the texts' width factors (§4.9).
fn dxf_faces(q: &Q) -> BTreeMap<FontKey, ew_export::DxfFace> {
    use ew_render_cpu::FontResolver as _;
    let project = q.get::<ProjectFontsQ>(());
    let typeface = match &project.state {
        TypefaceState::Loaded { name, .. } => Some(name.as_str()),
        _ => None,
    };
    project
        .set
        .faces()
        .map(|f| {
            let bold = f.weight == ew_text::Weight::Bold;
            let file = match typeface {
                Some(name) if !ew_text::bundled().faces().any(|b| b.key == f.key) => name.to_owned(),
                _ => format!(
                    "{}-{}.ttf",
                    f.family_name.replace(' ', ""),
                    if bold { "Bold" } else { "Regular" }
                ),
            };
            let face = ew_export::DxfFace {
                family: f.family_name.clone(),
                bold,
                file,
                cap: (f.metrics.cap_height, f.metrics.units_per_em),
                font: DrawingFonts.font(f.key),
            };
            (f.key, face)
        })
        .collect()
}

/// The date of `SOURCE_DATE_EPOCH` seconds (UTC); `None` before 0001-01-01 or after 9999-12-31.
pub fn date_from_epoch(seconds: i64) -> Option<PdfDate> {
    let secs = seconds.rem_euclid(86_400);
    let (year, month, day) = ew_store::clock::civil_from_days(seconds.div_euclid(86_400));
    Some(PdfDate {
        year: u16::try_from(year).ok().filter(|y| (1..=9999).contains(y))?,
        month: u8::try_from(month).ok()?,
        day: u8::try_from(day).ok()?,
        hour: u8::try_from(secs / 3600).ok()?,
        minute: u8::try_from(secs % 3600 / 60).ok()?,
        second: u8::try_from(secs % 60).ok()?,
    })
}

/// The model's date (FR-OUT-026): edited, else created, else 1980-01-01.
pub(crate) fn model_date(q: &Q) -> PdfDate {
    let m = &q.project().master;
    m.edited.or(m.created).map_or(PdfDate::ymd(1980, 1, 1), |d| {
        PdfDate::ymd(d.year(), d.month(), d.day())
    })
}

/// A [`std::hash::Hasher`] that feeds SHA-256: the `Hash` impls of the display-list types write their fields in
/// a fixed order (integers in the target's byte order, lengths as `usize`), so the digest is the same for the same
/// pages on every 64-bit little-endian target, whatever the record order or the thread count.
struct Sha256Hasher(Sha256);

impl std::hash::Hasher for Sha256Hasher {
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    fn finish(&self) -> u64 {
        0
    }
}

/// The content digest of an export (doc 09 §4.3 rule 2, the hash of the export input): SHA-256 over every page
/// (label, outline title and section, sheet size, destination, sheet display list) and the pinned SHA-256 of
/// every bundled font. The pages are derived values, so the digest is the same however the model was loaded
/// (bootstrapped tables, the saved project, a shuffled record order).
pub fn content_digest(pages: &[PdfPage]) -> String {
    use std::hash::Hash;
    let mut h = Sha256Hasher(Sha256::new());
    pages.len().hash(&mut h);
    for p in pages {
        p.label.hash(&mut h);
        p.title.hash(&mut h);
        p.section.hash(&mut h);
        p.width.hash(&mut h);
        p.height.hash(&mut h);
        p.destination.hash(&mut h);
        p.content.hash(&mut h);
    }
    for font in [
        ew_text::NOTO_SANS_REGULAR_SHA256,
        ew_text::NOTO_SANS_BOLD_SHA256,
        ew_text::NOTO_SANS_MATH_REGULAR_SHA256,
    ] {
        h.0.update(font);
    }
    format!("{:x}", h.0.finalize())
}

/// The PDF options of an export of `pages` (`labels`: the selected folio labels; `None`: every page) of the model
/// behind `q` (see the module documentation).
pub fn pdf_options(
    q: &Q,
    options: &ExportOptions,
    labels: Option<&[String]>,
    pages: &[PdfPage],
) -> PdfOptions {
    let date = options.date.unwrap_or_else(|| model_date(q));
    let selection = labels.map_or_else(|| "all".to_owned(), |l| l.join(","));
    let mono = if options.monochrome { " mono" } else { "" };
    PdfOptions {
        title: Some(ew_derive::printed_text(q, &q.project().master.description).to_owned()),
        creator: Some(format!("ElektraWatt {}", env!("CARGO_PKG_VERSION"))),
        monochrome: options.monochrome,
        document_id: format!(
            "ew-pdf/1 {} {} {:04}-{:02}-{:02} {selection}{mono} ew {} sha256:{}",
            q.project().id.as_uuid().hyphenated(),
            q.profile().version,
            date.year,
            date.month,
            date.day,
            env!("CARGO_PKG_VERSION"),
            content_digest(pages)
        ),
        ..PdfOptions::new(date)
    }
}

/// The outline title of a page: "101 Power Supply 1 - Main Current", its title in the project's language.
pub fn outline_title(q: &Q, entry: &PageEntry) -> String {
    format!(
        "{} {}",
        entry.folio,
        ew_derive::text_in(
            &q.get::<PageTitle>(entry.page),
            ew_derive::print_language(q).as_ref()
        )
    )
}

/// The outline section of a page: "Section 1 - Wiring Definition" in the language the project prints in; `None`
/// for front matter.
pub fn section_title(q: &Q, entry: &PageEntry) -> Option<String> {
    let s = q.sections().get(entry.section?)?;
    let title = ew_derive::text::section_title(s.number, &s.title);
    Some(ew_derive::text_in(&title, ew_derive::print_language(q).as_ref()).to_owned())
}

/// One selected page after phase 1.
struct Phase1 {
    entry: PageEntry,
    title: String,
    section: Option<String>,
    scene: ew_scene::page::PageScene,
    /// The underlays on the sheet, drawn under the page when the options ask for them; empty otherwise.
    underlay: DisplayList,
}

/// Phases 1 and 2 of the export job (see the module documentation): the sheet display lists of the selected
/// pages, the PDF options and the page findings, with the asset bytes its image items are drawn with
/// ([`ExportAssets`]).
///
/// # Errors
///
/// [`OutputError::Selection`] when the selection names a folio the page order does not have.
pub fn export_pages_with(
    q: &Q,
    options: &ExportOptions,
    assets: &ExportAssets,
) -> Result<ExportPages, OutputError> {
    match export_pages_hooked(q, options, assets, None) {
        Ok(pages) => Ok(pages),
        Err(Halt::Output(e)) => Err(e),
        // Without the job's controller nothing cancels.
        Err(Halt::Cancelled) => Err(OutputError::Selection(SelectionError::Cancelled)),
    }
}

/// Why a hooked export run stopped.
pub(crate) enum Halt {
    /// The export failed.
    Output(OutputError),
    /// A checkpoint met the cancel flag.
    Cancelled,
}

impl From<OutputError> for Halt {
    fn from(e: OutputError) -> Halt {
        Halt::Output(e)
    }
}

impl From<ew_jobs::Cancelled> for Halt {
    fn from(_: ew_jobs::Cancelled) -> Halt {
        Halt::Cancelled
    }
}

/// Phases 1 and 2 of the export with the job's controller `ctl`: before page i of n of the selection
/// `report(i, n, "building")`, after its scene `checkpoint("page")`; in the page phase each page first checks the
/// cancel flag (`checkpoint("draw")`) and is skipped when cancelled; after the phase `checkpoint("drawn")` and
/// `report(n, n, "drawing")`. Without `ctl` (`None`) this is [`export_pages_with`] exactly.
pub(crate) fn export_pages_hooked(
    q: &Q,
    options: &ExportOptions,
    assets: &ExportAssets,
    ctl: Option<&ew_jobs::JobCtl>,
) -> Result<ExportPages, Halt> {
    let order = q.get::<PageOrder>(());
    // The window (`screen`, which only the window sets) shows a report block's place as the one page of its folio; no
    // export or print takes it.
    let place = match (&options.pages, options.screen) {
        (PageSelection::Folios(items), true) if items.len() == 1 && order.by_folio(&items[0]).is_none() => {
            order.places.iter().find(|e| e.folio == items[0])
        }
        _ => None,
    };
    let picked: Vec<PageEntry> = match place {
        Some(e) => vec![e.clone()],
        None => options
            .pages
            .resolve(&order, q.sections())?
            .into_iter()
            .map(|i| order.entries[i].clone())
            .collect(),
    };
    if picked.is_empty() {
        return Err(OutputError::Selection(SelectionError::NoPages).into());
    }
    let total = u32::try_from(picked.len()).unwrap_or(u32::MAX);
    // Phase 1, on this thread through `q`: the memoised layers of every selected page.
    let mut phase1: Vec<Phase1> = Vec::with_capacity(picked.len());
    for (done, entry) in (0u32..).zip(picked) {
        if let Some(ctl) = ctl {
            ctl.report(ew_jobs::Progress {
                done,
                total,
                phase: "building",
            });
        }
        let scene = page_scene(q, &entry);
        let underlay = match entry.page {
            ew_derive::PageRef::Drawn(page) if options.underlays => scene
                .map
                .apply_display_list(&underlay::underlay_list(q, page, assets), None),
            _ => DisplayList::new(),
        };
        phase1.push(Phase1 {
            title: outline_title(q, &entry),
            section: section_title(q, &entry),
            scene,
            underlay,
            entry,
        });
        if let Some(ctl) = ctl {
            ctl.checkpoint("page")?;
        }
    }
    let kinds = PageKinds::of(phase1.iter().map(|p| &p.entry));
    let mut findings: Vec<PageFindingAt> = phase1
        .iter()
        .flat_map(|p| {
            p.scene.findings.iter().map(|f| PageFindingAt {
                folio: p.entry.folio.clone(),
                finding: f.clone(),
            })
        })
        .collect();
    // Phase 2, the page phase: every sheet list on its own, collected by page index; a page whose turn comes after a
    // cancel is skipped.
    let resolved = par_map(&phase1, options.parallelism, |_, p| {
        if let Some(ctl) = ctl {
            ctl.checkpoint("draw").ok()?;
        }
        let mut sheet = p.underlay.clone();
        sheet.items.extend(p.scene.sheet_list().items);
        if options.screen
            && let Some(list) = p.scene.layer(ew_dl::Layer::Highlights)
        {
            sheet.items.extend(
                p.scene
                    .map
                    .apply_display_list(list, Some(&p.scene.geometry))
                    .items,
            );
        }
        let (content, report) = ew_scene::images::resolve_images(&sheet, &|sha| assets.get(sha));
        let page = PdfPage {
            destination: page_destination(p.entry.page),
            label: p.entry.folio.clone(),
            title: p.title.clone(),
            section: p.section.clone(),
            width: p.scene.sheet_width,
            height: p.scene.sheet_height,
            content,
            placement: None,
        };
        Some((page, report))
    });
    if let Some(ctl) = ctl {
        ctl.checkpoint("drawn")?;
        ctl.report(ew_jobs::Progress {
            done: total,
            total,
            phase: "drawing",
        });
    }
    // A skipped page means a cancel, which the checkpoint above has seen already; this keeps the types honest.
    let resolved = resolved
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or(Halt::Cancelled)?;
    // The images that could not be drawn (bytes not held, a refused SVG, PNG or JPEG bytes that do not decode) are page
    // findings, after the scene's: no silent loss. The raster check uses the renderers' own
    // decoder, once per asset of the export.
    let mut decodes: BTreeMap<[u8; 32], bool> = BTreeMap::new();
    let mut pages = Vec::with_capacity(resolved.len());
    for (mut page, report) in resolved {
        let mut issues = report.issues;
        undecodable_rasters(&mut page.content.items, &mut decodes, &mut issues);
        findings.extend(image_findings(&page.label, issues));
        pages.push(page);
    }
    let labels: Option<Vec<String>> = match options.pages {
        PageSelection::All => None,
        PageSelection::Folios(_) | PageSelection::Sections(_) => {
            Some(pages.iter().map(|p| p.label.clone()).collect())
        }
    };
    Ok(ExportPages {
        options: pdf_options(q, options, labels.as_deref(), &pages),
        pages,
        findings,
        kinds,
    })
}

/// The findings of the images of the page `folio` that are not drawn: one per image and problem, however often the
/// page draws it (the logo in the title block and in the cover's right half).
fn image_findings(
    folio: &str,
    mut issues: Vec<ew_scene::images::ImageIssue>,
) -> impl Iterator<Item = PageFindingAt> {
    let mut seen = Vec::new();
    issues.retain(|i| {
        let first = !seen.contains(i);
        if first {
            seen.push(i.clone());
        }
        first
    });
    let folio = folio.to_owned();
    issues.into_iter().map(move |issue| PageFindingAt {
        folio: folio.clone(),
        finding: PageFinding::Image(issue),
    })
}

/// Adds an [`ImageProblem::Undecodable`](ew_scene::images::ImageProblem::Undecodable) issue for every PNG or JPEG item
/// of `items` (groups included, in list order) whose bytes are held but do not decode with the renderers' decoder
/// ([`ew_render_cpu::decode_image`]), and withdraws that item's bytes, so that no writer embeds them (the
/// SVG writer would otherwise copy them unchanged) and none decodes them again; `decodes` caches the verdict per asset
/// hash, once per export.
fn undecodable_rasters(
    items: &mut [ew_dl::Item],
    decodes: &mut BTreeMap<[u8; 32], bool>,
    issues: &mut Vec<ew_scene::images::ImageIssue>,
) {
    for item in items {
        match &mut item.kind {
            ew_dl::ItemKind::Group(g) => undecodable_rasters(&mut g.items, decodes, issues),
            ew_dl::ItemKind::Image(img)
                if !img.image.bytes.is_empty() && img.image.format != ew_dl::ImageFormat::Svg =>
            {
                let ok = *decodes.entry(img.image.sha256).or_insert_with(|| {
                    ew_render_cpu::decode_image(img.image.format, &img.image.bytes).is_some()
                });
                if !ok {
                    issues.push(ew_scene::images::ImageIssue {
                        sha256: img.image.sha256,
                        problem: ew_scene::images::ImageProblem::Undecodable(img.image.format),
                    });
                    img.image = Arc::new(ew_dl::ImageData {
                        sha256: img.image.sha256,
                        format: img.image.format,
                        bytes: Arc::from(&[][..]),
                    });
                }
            }
            _ => {}
        }
    }
}

/// The PDF of an export over `q` (phase 3: [`ew_export::pdf`] with the bundled fonts), its image items drawn with the
/// asset bytes `assets`.
///
/// # Errors
///
/// [`OutputError`] for a selection the page order does not have or pages the writer refuses.
pub fn export_pdf_with(
    q: &Q,
    options: &ExportOptions,
    assets: &ExportAssets,
) -> Result<PdfExport, OutputError> {
    let pages = export_pages_with(q, options, assets)?;
    let out = ew_export::pdf(&pages.pages, &pages.options, &DrawingFonts, None).map_err(OutputError::Pdf)?;
    Ok(PdfExport {
        bytes: out.bytes,
        report: out.report,
        pages: pages.pages.len(),
        findings: pages.findings,
        kinds: pages.kinds,
    })
}

/// The SVG set of an export over `q` (phase 3: [`ew_export::svg`], its page phase on the same parallelism), its image
/// items drawn with the asset bytes `assets`.
///
/// # Errors
///
/// [`OutputError`] for a selection the page order does not have or pages the writer refuses.
pub fn export_svg_with(
    q: &Q,
    options: &ExportOptions,
    assets: &ExportAssets,
) -> Result<SvgExport, OutputError> {
    let pages = export_pages_with(q, options, assets)?;
    raster::refuse_same_file_names(pages.pages.iter().map(|p| p.label.as_str()), svg_file_name)?;
    let out = ew_export::svg(
        &pages.pages,
        &svg_options(fonts(q), options.monochrome),
        None,
        options.parallelism,
    )
    .map_err(OutputError::Svg)?;
    Ok(SvgExport {
        files: out.files,
        report: out.report,
        findings: pages.findings,
    })
}

/// The connection grid of a page (`Page.grid`, ADR-0005, ADR-0027) as a rational pitch, with the page-to-sheet map
/// of the page's frame form (FR-PAG-029), so that a viewer draws the grid points where the page's connection points
/// print on the sheet: grid point `(i, j)` of the page lies at `offset + scale × (i, j) × num_nm / den` on the
/// sheet, `scale = sheet_scale_ppb / 10⁹`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PageGrid {
    /// The numerator of the pitch in nanometres on the page (`7_937_500` for QElectroTech's 10 px).
    pub num_nm: i64,
    /// The denominator of the pitch (`3` for QElectroTech's 10 px); at least 1.
    pub den: i64,
    /// The scale of the page-to-sheet map in parts per 10⁹ (`1_000_000_000` without a map).
    pub sheet_scale_ppb: u32,
    /// Where the page origin lands on the sheet, in nanometres (`(0, 0)` without a map).
    pub sheet_offset_nm: (i64, i64),
}

impl Session {
    /// The connection grid of the page labelled `folio` in the page order, with its page-to-sheet map
    /// ([`PageGrid`]); `None` when no page has that printed folio label. Reads the memoised `page_order`,
    /// `page_grid` and `page_frame` queries.
    pub fn page_grid(&self, folio: &str) -> Option<PageGrid> {
        let q = self.query();
        let order = q.get::<PageOrder>(());
        let entry = order.shown_by_folio(folio)?;
        let grid = *q.get::<PageGridOf>(entry.page);
        let frame = q.get::<PageFrameOf>(entry.page);
        let map = frame
            .as_ref()
            .as_ref()
            .map_or(ew_scene::forms::SheetMap::IDENTITY, |f| {
                ew_scene::forms::SheetMap::of(&f.form)
            });
        Some(PageGrid {
            num_nm: i64::try_from(grid.num()).unwrap_or(i64::MAX),
            den: i64::try_from(grid.den()).unwrap_or(i64::MAX),
            sheet_scale_ppb: map.scale_ppb,
            sheet_offset_nm: (map.offset.x.0, map.offset.y.0),
        })
    }

    /// The sheet display lists of an export of the current snapshot through the session's memo store
    /// ([`export_pages_with`]).
    ///
    /// # Errors
    ///
    /// [`OutputError::Selection`] when the selection names a folio the page order does not have.
    pub fn export_pages(&self, options: &ExportOptions) -> Result<ExportPages, OutputError> {
        export_pages_with(&self.query(), options, &self.export_assets())
    }

    /// The asset bytes of the current snapshot, for the image items of an export ([`ExportAssets`]).
    pub fn export_assets(&self) -> ExportAssets {
        ExportAssets::of(self.engine.model())
    }

    /// The PDF of the current snapshot (`ew export pdf`, doc 09 §4.2): the export job of this module through the
    /// session's memo store.
    ///
    /// # Errors
    ///
    /// [`OutputError`] for a selection the page order does not have or pages the writer refuses.
    pub fn export_pdf(&self, options: &ExportOptions) -> Result<PdfExport, OutputError> {
        export_pdf_with(&self.query(), options, &self.export_assets())
    }

    /// The SVG set of the current snapshot (`ew export svg`, doc 09 §4.4), one file per page.
    ///
    /// # Errors
    ///
    /// [`OutputError`] for a selection the page order does not have or pages the writer refuses.
    pub fn export_svg(&self, options: &ExportOptions) -> Result<SvgExport, OutputError> {
        export_svg_with(&self.query(), options, &self.export_assets())
    }

    /// The DXF set of the current snapshot (`ew export dxf`, doc 09 §4.4, §4.9), one file per page and the picture
    /// files they name ([`export_dxf_with`]); with `dwg_links` the hyperlinks name the pages' `.dwg` files.
    ///
    /// # Errors
    ///
    /// [`OutputError`] for a selection the page order does not have.
    pub fn export_dxf(
        &self,
        options: &ExportOptions,
        layers: &ew_export::DxfLayers,
        dwg_links: bool,
    ) -> Result<DxfExport, OutputError> {
        export_dxf_with(&self.query(), options, layers, dwg_links, &self.export_assets())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_dates_are_civil_utc_dates() {
        let d = date_from_epoch(0).unwrap();
        assert_eq!((d.year, d.month, d.day, d.hour), (1970, 1, 1, 0));
        // 2025-04-14T12:34:56Z.
        let d = date_from_epoch(1_744_634_096).unwrap();
        assert_eq!(
            (d.year, d.month, d.day, d.hour, d.minute, d.second),
            (2025, 4, 14, 12, 34, 56)
        );
        // 2024-02-29 (a leap day) and the day before 1970.
        let d = date_from_epoch(1_709_164_800).unwrap();
        assert_eq!((d.year, d.month, d.day), (2024, 2, 29));
        let d = date_from_epoch(-1).unwrap();
        assert_eq!(
            (d.year, d.month, d.day, d.hour, d.minute, d.second),
            (1969, 12, 31, 23, 59, 59)
        );
        assert!(date_from_epoch(i64::MAX / 2).is_none());
    }

    #[test]
    fn a_selection_needs_items() {
        assert_eq!(
            PageSelection::parse("101,103-106").unwrap(),
            PageSelection::Folios(vec!["101".into(), "103-106".into()])
        );
        assert!(PageSelection::parse("").is_err());
        assert!(PageSelection::parse("101,,102").is_err());
    }
}
