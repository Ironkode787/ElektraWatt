// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What an import finding says, as data (doc 14 §2.4): a message kind and its named arguments.
//!
//! An importer writes no sentence. It names what happened by a variant of its own enum ([`QetSay`], [`EplanSay`],
//! [`DxfSay`], [`TablesSay`], [`CatalogSay`]) whose fields are the arguments: a value of the source file (a name, a
//! path inside the source, a value as typed), a number, or the stored name of a word of the program (a unit).
//! The program words the finding in the reader's language when it shows or prints it, from the kind and the
//! arguments alone: the importer crates are permissive and hold no text of the program's.
//!
//! [`Say`] is the one form that a [`crate::ReportEntry`] carries and that an import run stores (`kind` and `args`
//! of `ew_schema::RunEntry`). Every kind is declared once, in this file, with the names of its arguments:
//! [`Say::kinds`] lists them, so that the texts of the program can be checked against the declaration.

use std::collections::BTreeMap;

pub use ew_schema::RunArg as Arg;

/// What a finding says: the name of its message kind and its arguments by name, in the order the kind declares them.
///
/// ```
/// use ew_interop_api::{DxfSay, Say};
///
/// let say = Say::from(DxfSay::DwgConverted { name: "plan.dwg".into() });
/// assert_eq!(say.kind, "dxf-dwg-converted");
/// assert_eq!(say.args.len(), 1);
/// ```
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Say {
    /// The message kind, such as `dxf-dwg-converted`.
    pub kind: &'static str,
    /// The arguments by name.
    pub args: Vec<(&'static str, Arg)>,
}

/// The kind and its arguments in one line (`tables-unknown: what=part, value=P1`), for logs and tests; a person reads
/// the program's words for it, never this.
impl std::fmt::Display for Say {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind)?;
        for (i, (name, arg)) in self.args.iter().enumerate() {
            f.write_str(if i == 0 { ": " } else { ", " })?;
            match arg {
                Arg::Number(n) => write!(f, "{name}={n}")?,
                Arg::Text(t) => write!(f, "{name}={t}")?,
            }
        }
        Ok(())
    }
}

impl Say {
    /// Every message kind with the names of its arguments, in declaration order.
    pub fn kinds() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
        KINDS.iter().copied()
    }

    /// The argument `name`.
    pub fn arg(&self, name: &str) -> Option<&Arg> {
        self.args.iter().find(|(n, _)| *n == name).map(|(_, a)| a)
    }

    /// The finding as an import run stores it: its kind and its arguments by name.
    pub fn stored(&self) -> (String, BTreeMap<String, Arg>) {
        (
            self.kind.to_owned(),
            self.args.iter().map(|(n, a)| ((*n).to_owned(), a.clone())).collect(),
        )
    }

    /// The finding a run stored as `kind` and `args`, or `None` for a kind this build does not know (one a newer
    /// build wrote). An argument the run lacks is empty text.
    pub fn from_stored(kind: &str, args: &BTreeMap<String, Arg>) -> Option<Say> {
        let (kind, names) = KINDS.iter().find(|(k, _)| *k == kind)?;
        Some(Say {
            kind,
            args: names
                .iter()
                .map(|n| (*n, args.get(*n).cloned().unwrap_or_else(|| Arg::Text(String::new()))))
                .collect(),
        })
    }
}

impl TablesSay {
    /// A reference to a record of kind `what` (its stored word, `part`) that does not exist.
    pub fn unknown(what: &str, value: impl AsRef<str>) -> TablesSay {
        TablesSay::Unknown {
            what: what.into(),
            value: value.as_ref().into(),
        }
    }

    /// As [`TablesSay::unknown`], for a value in column `column`.
    pub fn unknown_in(what: &str, value: impl AsRef<str>, column: &str) -> TablesSay {
        TablesSay::UnknownIn {
            what: what.into(),
            value: value.as_ref().into(),
            column: column.into(),
        }
    }
}

/// Declares the message kinds of the importers: per enum one variant for each kind, with its kind name after `=` and
/// the names of its arguments in braces (each an [`Arg`]); the enum converts into [`Say`], and `KINDS` lists every
/// kind with the names of its arguments.
macro_rules! says {
    ($(
        $(#[$enum_meta:meta])*
        pub enum $name:ident {
            $( $(#[$meta:meta])* $variant:ident $({ $($arg:ident),+ $(,)? })? = $kind:literal, )+
        }
    )+) => {
        $(
            $(#[$enum_meta])*
            #[derive(Clone, PartialEq, Eq, Hash, Debug)]
            pub enum $name {
                $(
                    $(#[$meta])*
                    $variant $({ $(
                        #[doc = concat!("The `", stringify!($arg), "` of the finding.")]
                        $arg: Arg
                    ),+ })?
                ),+
            }

            impl From<$name> for Say {
                fn from(say: $name) -> Say {
                    match say {
                        $( $name::$variant $({ $($arg),+ })? => Say {
                            kind: $kind,
                            args: vec![ $($((stringify!($arg), $arg)),+)? ],
                        } ),+
                    }
                }
            }
        )+

        /// Every kind with the names of its arguments.
        const KINDS: &[(&str, &[&str])] = &[ $($( ($kind, &[ $($(stringify!($arg)),+)? ]), )+)+ ];
    };
}

says! {
    /// The findings of the import of the tables of the `ew` dialect (`ew-import-tables`): a table or a column that is
    /// left out, a cell that does not read, and a row dropped with the reason. A name of a column is the source's own.
    pub enum TablesSay {
        /// A column the table does not know is ignored.
        ColumnUnknown { column } = "tables-column-unknown",
        /// A table is refused: columns it requires are missing (`columns` joined by commas).
        ColumnsMissing { columns } = "tables-columns-missing",
        /// A row is dropped: its key is not in Unicode NFC.
        RowKeyNotNfc = "tables-row-key-not-nfc",
        /// A row is dropped: its key is empty.
        RowKeyEmpty = "tables-row-key-empty",
        /// A row is dropped: its key is used by an earlier row.
        RowKeyDuplicate = "tables-row-key-duplicate",
        /// Findings beyond the report's cap are not listed.
        FindingsCapped { count, limit } = "tables-findings-capped",
        /// A file that is no `.csv` is ignored.
        FileNotCsv = "tables-file-not-csv",
        /// A table the dialect does not know is ignored.
        TableUnknown = "tables-table-unknown",
        /// A table is refused: the file starts with a byte order mark.
        CsvBom = "tables-csv-bom",
        /// A table is refused: the file is not valid UTF-8.
        CsvNotUtf8 { line } = "tables-csv-not-utf8",
        /// A table is refused: the file has no header record.
        CsvEmpty = "tables-csv-empty",
        /// A table is refused: a header name is empty.
        CsvEmptyColumnName { column } = "tables-csv-empty-column-name",
        /// A table is refused: two header names are equal.
        CsvDuplicateColumn { name } = "tables-csv-duplicate-column",
        /// A table is refused: an empty line.
        CsvEmptyLine { line } = "tables-csv-empty-line",
        /// A table is refused: a stray quote.
        CsvStrayQuote { line, column } = "tables-csv-stray-quote",
        /// A table is refused: a stray carriage return.
        CsvStrayCr { line, column } = "tables-csv-stray-cr",
        /// A table is refused: a quoted field is not closed.
        CsvUnterminatedQuote { line, column } = "tables-csv-unterminated-quote",
        /// A table is refused: a record has another number of fields than the header.
        CsvRaggedRow { line, expected, found } = "tables-csv-ragged-row",
        /// A cell the row needs is empty.
        CellEmpty { column } = "tables-cell-empty",
        /// A cell is no identifier (`reason` is the identifier rule's own text).
        CellNotIdent { column, value, reason } = "tables-cell-not-ident",
        /// A cell is no unsigned integer.
        CellNotUint { column, value } = "tables-cell-not-uint",
        /// A number is out of range.
        CellOutOfRange { column, value } = "tables-cell-out-of-range",
        /// A cell is no integer.
        CellNotInt { column, value } = "tables-cell-not-int",
        /// A cell is no decimal (`reason` is the decimal rule's own text).
        CellNotDec { column, value, reason } = "tables-cell-not-dec",
        /// A cell is neither `true` nor `false`.
        CellNotBool { column, value } = "tables-cell-not-bool",
        /// A cell is no date (`reason` is the date rule's own text).
        CellNotDate { column, value, reason } = "tables-cell-not-date",
        /// A list cell has an empty or padded item.
        CellListMalformed { column, value } = "tables-cell-list-malformed",
        /// A cell is none of the names its column takes (`names` joined by commas).
        CellNotOneOf { column, value, names } = "tables-cell-not-one-of",
        /// A list of lengths has another number of lengths.
        CellLengthCount { column, expected, found } = "tables-cell-length-count",
        /// An item of a list is no point `u v`.
        CellNotPoint { column, value } = "tables-cell-not-point",
        /// An item of technical data is no `key=value`.
        CellTechMalformed { column, value } = "tables-cell-tech-malformed",
        /// The unit of a technical value does not read (`reason` is the unit rule's own text).
        CellTechUnit { column, unit, reason } = "tables-cell-tech-unit",
        /// The unit of a technical value is not a unit of the format.
        CellTechUnitUnknown { column, unit } = "tables-cell-tech-unit-unknown",
        /// A key of a keyed cell is repeated.
        CellKeyRepeated { column } = "tables-cell-key-repeated",
        /// A colour cell does not read (`reason` is the colour rule's own text).
        CellColourInvalid { column, value, reason } = "tables-cell-colour-invalid",
        /// A foreign colour code is kept (lenient import), with the IEC code it stands for.
        ColourForeign { column, alias, code } = "tables-colour-foreign",
        /// Several foreign colour codes are kept (`pairs` is `BR → BN, SW → BK`).
        ColourForeignMany { column, pairs } = "tables-colour-foreign-many",
        /// A foreign colour code refuses the row of a strict import.
        ColourForeignRefused { column, alias, code } = "tables-colour-foreign-refused",
        /// Several foreign colour codes refuse the row of a strict import.
        ColourForeignManyRefused { column, pairs } = "tables-colour-foreign-many-refused",
        /// A reference to a record that does not exist (`what` is the record's kind by its stored name: `part`,
        /// `device`, `interruption-point`, `fndef` ...).
        Unknown { what, value } = "tables-unknown",
        /// As [`TablesSay::Unknown`], in a column.
        UnknownIn { what, value, column } = "tables-unknown-in",
        /// A row's parent chain is a cycle (`what` names the table's rows by their stored word).
        ParentCycle { what } = "tables-parent-cycle",
        /// A row's parent was dropped.
        ParentDropped { parent } = "tables-parent-dropped",
        /// An endpoint names a function that is no interruption point.
        NotInterruptionPoint { value } = "tables-not-interruption-point",
        /// An interruption point has no CP.
        InterruptionPointNoCp { value } = "tables-interruption-point-no-cp",
        /// A text is no endpoint (`<device>:<cp>`, `ip:<point>` or `@<junction>`).
        NotEndpoint { value } = "tables-not-endpoint",
        /// The CP of a terminal needs a selector (`/a`, `/s1`, `/field`).
        TerminalCpNeedsSelector { value } = "tables-terminal-cp-needs-selector",
        /// The occurrence number of an endpoint (`#n`) is not a number.
        OccurrenceBad { value } = "tables-occurrence-bad",
        /// Occurrences of an endpoint count from 1.
        OccurrenceFromOne { value } = "tables-occurrence-from-one",
        /// A device has no CP of that designation.
        DeviceNoCp { device, designation } = "tables-device-no-cp",
        /// An endpoint names several CPs.
        EndpointAmbiguous { value, count, designation } = "tables-endpoint-ambiguous",
        /// An endpoint names an occurrence that does not exist.
        OccurrenceOf { value, index, count } = "tables-occurrence-of",
        /// A terminal has no CP for a selector.
        TerminalNoCp { terminal, selector } = "tables-terminal-no-cp",
        /// A selector names several CPs of a terminal.
        TerminalCpAmbiguous { terminal, selector, count } = "tables-terminal-cp-ambiguous",
        /// A frame cell's row is not A to H.
        FrameRowRange { cell } = "tables-frame-row-range",
        /// A frame cell's column is not 0 to 16.
        FrameColumnRange { cell } = "tables-frame-column-range",
        /// A position is off the page grid (positions are never snapped).
        PlaceOffGrid = "tables-place-off-grid",
        /// No grid position puts a symbol's anchor on the cell position.
        PlaceUnreachable = "tables-place-unreachable",
        /// A position is out of range.
        PlaceOutOfRange = "tables-place-out-of-range",
        /// A column needs another column.
        ColumnNeeds { column, other } = "tables-column-needs",
        /// Several columns need another column (`columns` joined by commas).
        ColumnsNeed { columns, other } = "tables-columns-need",
        /// A column is required where another is given.
        ColumnRequiredWith { column, other } = "tables-column-required-with",
        /// A conductor's or a connection's cable is no device with the cable aspect.
        NotCableDevice { value } = "tables-not-cable-device",
        /// As [`TablesSay::NotCableDevice`], for a value in a column.
        NotCableDeviceIn { value, column } = "tables-not-cable-device-in",
        /// A route needs a page.
        RouteNeedsPage = "tables-route-needs-page",
        /// The kind of a connection is not supported.
        KindUnsupported { value } = "tables-kind-unsupported",
        /// The cable of a connection is only read for the kind `bus`.
        CableOnlyForBus = "tables-cable-only-for-bus",
        /// Both endpoints of a row are the same.
        EndpointsSame = "tables-endpoints-same",
        /// An end of a route is no CP drawn on the connection's page.
        RouteEndNotDrawn { value } = "tables-route-end-not-drawn",
        /// A corner of a route is out of range.
        RouteCornerOutOfRange = "tables-route-corner-out-of-range",
        /// An end's point of a route is off the page grid.
        RouteEndOffGrid = "tables-route-end-off-grid",
        /// A corner of a route is off the page grid.
        RouteCornerOffGrid = "tables-route-corner-off-grid",
        /// An item of a route is neither `<cell>` nor `<cell> <dx> <dy>`.
        RouteItemBad { value } = "tables-route-item-bad",
        /// An offset of a route is no whole number of px.
        RoutePxBad { value } = "tables-route-px-bad",
        /// A connection is dropped with its junction.
        JunctionDropped { value } = "tables-junction-dropped",
        /// A junction's sequence names a connection that does not exist.
        SequenceUnknownConnection { value } = "tables-sequence-unknown-connection",
        /// A junction's sequence names a connection that does not end at it.
        SequenceNotAtJunction { connection, junction } = "tables-sequence-not-at-junction",
        /// A junction's sequence lists a connection twice.
        SequenceListedTwice { connection } = "tables-sequence-listed-twice",
        /// A connection ends at a junction but its sequence lacks it.
        SequenceMissing { connection, junction } = "tables-sequence-missing",
        /// The tag scheme of a device is none of the three.
        SchemeInvalid { value } = "tables-scheme-invalid",
        /// An item of the strip groups is no `<from>-<to>:<caption>`.
        StripGroupBad { value } = "tables-strip-group-bad",
        /// The length of a cable is no length in millimetres.
        CableLengthBad { value } = "tables-cable-length-bad",
        /// A device is a strip and a cable.
        StripAndCable = "tables-strip-and-cable",
        /// The key of a row must be `<strip>:<designation>`.
        KeyMustBe { key } = "tables-key-must-be",
        /// A terminal's strip is no strip.
        NotStrip { value } = "tables-not-strip",
        /// A function's part is not the one that first declares the FnDef (`role` is `main` or `aux`).
        TemplateOrigin { part, template, fndef, role } = "tables-template-origin",
        /// An interruption point has no device.
        InterruptionPointHasNoDevice = "tables-interruption-point-has-no-device",
        /// A function other than an interruption point needs a device.
        DeviceEmpty = "tables-device-empty",
        /// An item of the CP aliases is no `<designation>=<alias>`.
        CpAliasBad { value } = "tables-cp-alias-bad",
        /// An item of the CP aliases names no single CP.
        CpAliasNoSingleCp { value } = "tables-cp-alias-no-single-cp",
        /// A device has a second main function.
        MainFunctionRepeats { device } = "tables-main-function-repeats",
        /// Two aliases of one CP.
        CpAliasRepeats = "tables-cp-alias-repeats",
        /// A device has no main function.
        NoMainFunction { device } = "tables-no-main-function",
        /// An item of `slot_pos` is no `<slot> <x> <y>`.
        SlotPosBad { value } = "tables-slot-pos-bad",
        /// The orientation is no letter A to H.
        OrientBad { value } = "tables-orient-bad",
        /// An interruption point is drawn with other functions.
        InterruptionPointDrawnAlone = "tables-interruption-point-drawn-alone",
        /// The functions of a representation belong to different devices.
        FunctionsOfDifferentDevices = "tables-functions-of-different-devices",
        /// An interruption point already has a representation.
        InterruptionPointDrawnTwice { value } = "tables-interruption-point-drawn-twice",
        /// An interruption point is drawn with the arrow of the other direction (`direction`: `source` or `target`,
        /// `arrow`: `outgoing` or `incoming`).
        InterruptionPointWrongArrow { direction, arrow, symbol } = "tables-interruption-point-wrong-arrow",
        /// A symbol has no such arrangement.
        SymbolNoArrangement { symbol, arrangement } = "tables-symbol-no-arrangement",
        /// A symbol has no such text slot.
        SymbolNoTextSlot { symbol, slot } = "tables-symbol-no-text-slot",
        /// A representation moves a slot twice.
        SlotMovedTwice { slot } = "tables-slot-moved-twice",
        /// The geometry of a black box is off the page grid.
        BlackBoxOffGrid = "tables-black-box-off-grid",
        /// An interruption point has no representation.
        InterruptionPointUndrawn = "tables-interruption-point-undrawn",
        /// An assembly already has an order code with this `n`.
        OrderCodeRepeats { assembly, n } = "tables-order-code-repeats",
        /// An order code lists a device twice.
        CoversListedTwice { key } = "tables-covers-listed-twice",
        /// An order code covers a device that is no descendant of its assembly.
        CoversNotDescendant { key, assembly } = "tables-covers-not-descendant",
        /// A logical net's data rate is 0.
        RateZero = "tables-rate-zero",
        /// The address of a bus port is none of the allowed ones.
        AddressInvalid { value } = "tables-address-invalid",
        /// A function was dropped.
        FunctionDropped { value } = "tables-function-dropped",
        /// A rail's path is not two points.
        PathRailPoints { count } = "tables-path-rail-points",
        /// A duct's path has fewer than two points.
        PathDuctPoints { count } = "tables-path-duct-points",
        /// A segment of a carrier's path has no length.
        PathNoLength { index } = "tables-path-no-length",
        /// A segment of a carrier's path is neither horizontal nor vertical.
        PathSlanted { index } = "tables-path-slanted",
        /// A location already has a layout space.
        LocationHasSpace { first } = "tables-location-has-space",
        /// The plate's frame is one point.
        PlateFrameOnePoint = "tables-plate-frame-one-point",
        /// A layout space already has an enclosure.
        SpaceHasEnclosure { first } = "tables-space-has-enclosure",
        /// A rail's profile is none of the four.
        RailProfileBad = "tables-rail-profile-bad",
        /// A duct's size is not two lengths greater than 0.
        DuctSizeBad = "tables-duct-size-bad",
        /// A position on a rail is negative.
        RailPositionNegative = "tables-rail-position-negative",
        /// A device does not use the part a placement names.
        DeviceNotUsingPart { device, part } = "tables-device-not-using-part",
        /// A placement's carrier is a duct.
        CarrierIsDuct { carrier } = "tables-carrier-is-duct",
        /// A device is already placed with this part.
        DeviceAlreadyPlaced { device, first } = "tables-device-already-placed",
        /// A clamp cell is none of `a` to `z`, `s<n>` and `rail`.
        ClampBad { column, value } = "tables-clamp-bad",
        /// An index of a part's CP pattern is repeated.
        PatternIndexRepeats { index } = "tables-pattern-index-repeats",
        /// A template function lists no pattern index.
        TemplateCpsEmpty = "tables-template-cps-empty",
        /// A template names an index the part's CP pattern lacks.
        TemplateCpNotInPattern { value } = "tables-template-cp-not-in-pattern",
        /// The indexes of a part's CP pattern repeat.
        PatternIndexesRepeat = "tables-pattern-indexes-repeat",
        /// The configuration project of a station was dropped.
        StationDropped { value } = "tables-station-dropped",
        /// An item of the solenoids is no `<solenoid>:<channel expression>`.
        SolenoidBad { value } = "tables-solenoid-bad",
        /// An item of `io` is no `<in|out>:<bits>[:<digital|analog>]`.
        IoBad { value } = "tables-io-bad",
        /// A module already has this channel.
        ChannelRepeats { module, number } = "tables-channel-repeats",
        /// A channel's binding is a junction.
        BindingIsJunction = "tables-binding-is-junction",
        /// A device link has the same device at both ends.
        EndsSameDevice = "tables-ends-same-device",
        /// `profiles.csv` has no row for a profile table.
        ProfileRowMissing { kind } = "tables-profile-row-missing",
        /// A profile of a kind is given twice.
        ProfileRepeats { kind } = "tables-profile-repeats",
        /// The company colour code is no `<code>:<base>:<shade>`.
        DbuCodeBad { value } = "tables-dbu-code-bad",
        /// A cell is no JSON (`reason` is the parser's own text).
        CellNotJson { column, reason } = "tables-cell-not-json",
        /// A size of a class differs from the one of an earlier row.
        SizeDiffers { class, size, first } = "tables-size-differs",
        /// `folio_from` is above `folio_to`.
        FolioRangeReversed = "tables-folio-range-reversed",
        /// The grid is neither `qet10` nor `mm4`.
        GridBad { value } = "tables-grid-bad",
        /// `view_surface` and `view_datum` go together.
        ViewColumnsGoTogether = "tables-view-columns-go-together",
        /// `view_datum` is one point.
        ViewDatumOnePoint = "tables-view-datum-one-point",
        /// A surface view goes on a panel layout page.
        SurfaceViewNeedsPanelLayout = "tables-surface-view-needs-panel-layout",
        /// `embedded_page` and `embedded_rect` go together.
        EmbeddedColumnsGoTogether = "tables-embedded-columns-go-together",
        /// A page-oriented block needs `first_folio`.
        BlockNeedsFirstFolio = "tables-block-needs-first-folio",
        /// A rectangle cell is no `x0;y0;x1;y1`.
        RectBad { value } = "tables-rect-bad",
        /// A numbering format contains the product sign.
        FormatProductSign { column } = "tables-format-product-sign",
        /// A numbering format has an unclosed brace.
        FormatUnclosed { column, format } = "tables-format-unclosed",
        /// A numbering format has an unknown token.
        FormatUnknownToken { column, token, format } = "tables-format-unknown-token",
        /// A numbering format has a stray closing brace.
        FormatStrayBrace { column, format } = "tables-format-stray-brace",
        /// The numbering format is required with the other numbering columns.
        NumberingFormatRequired = "tables-numbering-format-required",
        /// `project.csv` holds more than one row.
        ProjectOneRow = "tables-project-one-row",
        /// A supply needs its nominal voltage and its frequency.
        SupplyNeedsValues = "tables-supply-needs-values",
        /// The checker of a revision is its author.
        CheckerIsAuthor = "tables-checker-is-author",
        /// A second revision is open.
        SecondOpenRevision = "tables-second-open-revision",
        /// A page is listed twice in a revision's changed pages.
        ChangedPageTwice { value } = "tables-changed-page-twice",
        /// The key of a revision is no label.
        RevisionLabelBad = "tables-revision-label-bad",
    }

    /// The findings of the parts import from a table (`ew-import-catalog`), which the EPLAN parts readers share.
    pub enum CatalogSay {
        /// A manufacturer cell was mapped to a record of the master list through its aliases.
        MakerAliased { maker, name, key } = "catalog-maker-aliased",
        /// A manufacturer the master list does not know was recorded as a new one.
        MakerNew { name, key } = "catalog-maker-new",
        /// A column the map names (as a member of the part) is not in the table.
        MapColumnMissing { header, member } = "catalog-map-column-missing",
        /// A column of the table the map does not name.
        ColumnUnmapped { header } = "catalog-column-unmapped",
        /// Rows have values beyond the last header.
        RowsBeyondHeader { count } = "catalog-rows-beyond-header",
        /// A part number names several parts ("A / B"): imported as the candidates.
        PartNumberSplit { number, count, candidates } = "catalog-part-number-split",
        /// A row repeats an earlier row with the same content.
        RowRepeats { line } = "catalog-row-repeats",
        /// A row has no part number.
        RejectNoPartNumber = "catalog-reject-no-part-number",
        /// A row has no manufacturer.
        RejectNoManufacturer = "catalog-reject-no-manufacturer",
        /// A mapped cell holds a spreadsheet error.
        RejectErrorCell { column, error } = "catalog-reject-error-cell",
        /// The manufacturer names several records of the master list (`keys` joined by commas).
        RejectMakerAmbiguous { maker, keys } = "catalog-reject-maker-ambiguous",
        /// The manufacturer has no letters or digits.
        RejectMakerNoLetters { maker } = "catalog-reject-maker-no-letters",
        /// The part number has no letters or digits.
        RejectNumberNoLetters { number } = "catalog-reject-number-no-letters",
        /// A row repeats an earlier row's manufacturer and part number with other content.
        RejectRepeats { line } = "catalog-reject-repeats",
        /// The held version of the part cannot be bumped.
        RejectNoNextVersion { version } = "catalog-reject-no-next-version",
        /// The host refused the row's part, in its own words (`reason`).
        RejectHost { reason } = "catalog-reject-host",
        /// A part kind cell names no kind.
        RejectKindUnknown { column, kind } = "catalog-reject-kind-unknown",
        /// An order unit cell names no order unit.
        RejectUnitUnknown { column, unit } = "catalog-reject-unit-unknown",
        /// A GTIN cell is not 8, 12, 13 or 14 digits.
        RejectGtin { column, value } = "catalog-reject-gtin",
        /// A technical value has a unit the format does not know.
        RejectTechUnit { column, value, unit } = "catalog-reject-tech-unit",
        /// A technical value cell does not read (`reason` is the reader's own text).
        RejectTechValue { column, value, reason } = "catalog-reject-tech-value",
        /// A manufacturer cannot be recorded (`reason` is the reader's own text).
        RejectMakerUnrecordable { maker, reason } = "catalog-reject-maker-unrecordable",
        /// A value of the row does not parse (`reason` is the reader's own text).
        RejectValueUnparsed { reason } = "catalog-reject-value-unparsed",
    }

    /// The findings of the DXF and DWG imports (EW-IMP-251 to 257) and of the symbol wizard.
    pub enum DxfSay {
        /// The drawing names no unit; it was read in the unit chosen (`unit` is the unit's short name, `mm`).
        UnitChosen { unit } = "dxf-unit-chosen",
        /// An item has a coordinate that is not a number.
        ItemNotNumber = "dxf-item-not-number",
        /// An item lies outside the coordinate range of a page.
        ItemOutOfRange = "dxf-item-out-of-range",
        /// A spline has more control points than an import reads.
        SplineTooLarge { limit } = "dxf-spline-too-large",
        /// A block is nested deeper than an import follows.
        BlockTooDeep { block, limit } = "dxf-block-too-deep",
        /// Items on a layer that is off or frozen were not imported.
        LayerHidden { layer, count } = "dxf-layer-hidden",
        /// Texts in an SHX font are drawn in another family.
        ShxSubstituted { font, family } = "dxf-shx-substituted",
        /// Entities of a type no import reads were left out.
        EntitiesUnsupported { entity, count } = "dxf-entities-unsupported",
        /// An image or an external reference was not opened; a frame stands in for it.
        ExternalFile { name } = "dxf-external-file",
        /// Hatches in a pattern were reduced to their outline.
        HatchPattern { pattern, count } = "dxf-hatch-pattern",
        /// A DWG was converted to DXF before the import (EW-IMP-257).
        DwgConverted { name } = "dxf-dwg-converted",
        /// A block names no connection points.
        BlockNoPins { block } = "dxf-block-no-pins",
        /// The connection points of a block moved onto the connection grid (`moved` in millimetres).
        PinsSnapped { block, moved } = "dxf-pins-snapped",
        /// As [`DxfSay::PinsSnapped`], with the factor that puts their spacing on the grid.
        PinsSnappedScalable { block, moved, factor } = "dxf-pins-snapped-scalable",
    }
}
