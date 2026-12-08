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
            self.args
                .iter()
                .map(|(n, a)| ((*n).to_owned(), a.clone()))
                .collect(),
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
                .map(|n| {
                    (
                        *n,
                        args.get(*n).cloned().unwrap_or_else(|| Arg::Text(String::new())),
                    )
                })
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
        CellTechUnit { column, symbol, reason } = "tables-cell-tech-unit",
        /// The unit of a technical value is not a unit of the format.
        CellTechUnitUnknown { column, symbol } = "tables-cell-tech-unit-unknown",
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
        /// The quick fix of a foreign colour: use the IEC codes (`codes`, listed).
        FixUseColours { codes } = "tables-fix-use-colours",
        /// A reference to a record that does not exist (`what` is the record's kind by its stored name: `part`,
        /// `device`, `interruption-point`, `fndef` ...).
        Unknown { what, value } = "tables-unknown",
        /// As [`TablesSay::Unknown`], in a column.
        UnknownIn { what, value, column } = "tables-unknown-in",
        /// A row's parent chain is a cycle (`rows` names the table's rows).
        ParentCycle { rows } = "tables-parent-cycle",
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

    /// The findings of the QElectroTech imports (project, element definition, collection): the element definitions'
    /// primitives, the project's folios, elements, wires, strips, tables and cross-references. A name, a value and a
    /// label are the source file's own.
    pub enum QetSay {
        // The primitives of an element definition.
        /// A style pair of a primitive is not supported.
        StyleUnsupported { name, value } = "qet-style-unsupported",
        /// Further unsupported style pairs of a primitive were dropped.
        StylePairsDropped { count } = "qet-style-pairs-dropped",
        /// Further style pairs of a primitive were not parsed.
        StylePairsNotParsed { count, limit } = "qet-style-pairs-not-parsed",
        /// Unsupported style pairs of a definition beyond the budget were dropped.
        StylePairsOverBudget { count, limit } = "qet-style-pairs-over-budget",
        /// Findings of a definition beyond the cap are not listed.
        FindingsOverCap { count, limit } = "qet-findings-over-cap",
        /// A line end is not supported: drawn without a marker.
        LineEndUnsupported { value } = "qet-line-end-unsupported",
        /// An arc's fill is not supported: drawn unfilled.
        ArcFillUnsupported = "qet-arc-fill-unsupported",
        /// A terminal's type is not supported.
        TerminalTypeUnsupported { value } = "qet-terminal-type-unsupported",
        /// An alignment is not supported (`attribute` is the QET attribute, `used` the alignment used instead).
        AlignmentUnsupported { attribute, value, used } = "qet-alignment-unsupported",
        /// A font does not read: the default style is used.
        FontNotUnderstood { value } = "qet-font-not-understood",
        /// A font size does not read: the default style is used.
        SizeNotUnderstood { value } = "qet-size-not-understood",
        /// A font family is substituted by the default family (`by`).
        FontSubstituted { family, by } = "qet-font-substituted",
        /// As [`QetSay::FontSubstituted`], for a family outside the font table.
        FontSubstitutedNoTable { family, by } = "qet-font-substituted-no-table",
        /// A text's colour is dropped.
        TextColourDropped { value } = "qet-text-colour-dropped",
        /// An element of a definition or a project no import reads is dropped.
        ElementUnsupported { name } = "qet-element-unsupported",
        /// A name of a definition in a language that is no language tag is dropped.
        NameLanguageDropped { value } = "qet-name-language-dropped",
        // An item that is skipped, with the reason.
        /// An attribute is missing.
        ItemAttributeMissing { name } = "qet-item-attribute-missing",
        /// An attribute's value does not read (`why`: `syntax`, `too-long` or `out-of-range`).
        ItemAttributeBad { name, value, why } = "qet-item-attribute-bad",
        /// A value is out of its range or does not read (`attribute` is the QET attribute, `why` as above).
        ItemValueBad { attribute, why } = "qet-item-value-bad",
        /// A marker's coordinate is out of range.
        ItemMarkerCoordinate = "qet-item-marker-coordinate",
        /// A line's length is out of range.
        ItemLineLength = "qet-item-line-length",
        /// A marker's radius is out of range.
        ItemMarkerRadius = "qet-item-marker-radius",
        /// A polygon has fewer than two points.
        ItemPolygonPoints { count } = "qet-item-polygon-points",
        /// A terminal's orientation is not understood.
        ItemTerminalOrientation { value } = "qet-item-terminal-orientation",
        /// A user property's name is empty.
        ItemUserPropertyEmpty = "qet-item-user-property-empty",
        /// A user property's name is no identifier (`reason` is the identifier rule's own text).
        ItemUserPropertyBad { name, reason } = "qet-item-user-property-bad",
        /// A text has too many lines.
        ItemTextLines = "qet-item-text-lines",
        /// A text line is out of range.
        ItemTextLineRange = "qet-item-text-line-range",
        /// A `text_from` is not understood.
        ItemTextFromBad { value } = "qet-item-text-from-bad",
        /// The composite identifier does not read (`reason` is the identifier rule's own text).
        ItemCompositeBad { reason } = "qet-item-composite-bad",
        // The project.
        /// A label is carried by several elements: kept as a frozen tag.
        LabelShared { label } = "qet-label-shared",
        /// A label does not fit the page rule: kept as a frozen tag.
        LabelOffRule { label } = "qet-label-off-rule",
        /// A label is no identifier: kept as text.
        LabelNotIdent { label } = "qet-label-not-ident",
        /// A slave element has no linked master.
        SlaveWithoutMaster = "qet-slave-without-master",
        /// Elements have no label.
        ElementsUnlabelled { count, letter } = "qet-elements-unlabelled",
        /// An element information is kept as text.
        ElementInfoKept { name, count } = "qet-element-info-kept",
        /// An element's text is skipped: bad position.
        ElementTextBadPosition { number } = "qet-element-text-bad-position",
        /// An element is dropped: its position is out of range.
        ElementDroppedPosition = "qet-element-dropped-position",
        /// An element is dropped: its definition is not found or refused.
        ElementDroppedDefinition { path } = "qet-element-dropped-definition",
        /// An element's UUID is shared with an earlier element.
        ElementUuidShared = "qet-element-uuid-shared",
        /// A thumbnail element is a graphic and is not imported.
        ThumbnailGraphic = "qet-thumbnail-graphic",
        /// An element has no function semantics: a generic black box.
        BlackBox = "qet-black-box",
        /// A pass-through pair has other terminals than two.
        PassThroughTerminals { count } = "qet-pass-through-terminals",
        /// Findings beyond the per-project cap are not listed (`per_code` is `EW-IMP-004: 3, EW-IMP-006: 1`).
        ProjectFindingsCapped { count, limit, per_code } = "qet-project-findings-capped",
        // The items of a folio.
        /// A free text is skipped: bad position.
        FreeTextBadPosition = "qet-free-text-bad-position",
        /// A shape is skipped: a point has no x or y.
        ShapePointNoXy = "qet-shape-point-no-xy",
        /// A shape is skipped: fewer than two points.
        ShapeFewPoints = "qet-shape-few-points",
        /// A shape is skipped: its type is not understood.
        ShapeTypeUnknown { value } = "qet-shape-type-unknown",
        /// A shape is skipped: a coordinate is out of range (`why`: `syntax`, `too-long` or `out-of-range`).
        ShapeOutOfRange { why } = "qet-shape-out-of-range",
        /// A dash-dot-dot pen is drawn dash-dot.
        ShapeDashDotDot = "qet-shape-dash-dot-dot",
        /// A pen style is drawn solid.
        ShapePenStyle { value } = "qet-shape-pen-style",
        /// A pen colour is drawn black.
        ShapePenColour { value } = "qet-shape-pen-colour",
        /// A brush is drawn solid.
        ShapeBrush { value } = "qet-shape-brush",
        /// An image is skipped: the file is larger than the limit.
        ImageTooLarge { size, limit } = "qet-image-too-large",
        /// An image is skipped: the file is refused (`reason` is the image reader's own text).
        ImageRefused { reason } = "qet-image-refused",
        /// An image is skipped: it has no size of its own.
        ImageNoSize = "qet-image-no-size",
        /// An image is skipped: bad position.
        ImageBadPosition = "qet-image-bad-position",
        /// An image is skipped: its corner is out of range.
        ImageOutOfRange { why } = "qet-image-out-of-range",
        /// An image's rotation is dropped.
        ImageRotationDropped = "qet-image-rotation-dropped",
        // The project file.
        /// A collection path is given twice.
        CollectionPathTwice = "qet-collection-path-twice",
        /// An element definition is refused (`reason` is the importer's own text).
        DefinitionRefused { reason } = "qet-definition-refused",
        /// The symbol map binds elements to a function definition.
        SymbolMapBound { file, line, count, key } = "qet-symbol-map-bound",
        /// No element of the set uses the definition a symbol map row names.
        SymbolMapUnused { file, line } = "qet-symbol-map-unused",
        /// A per-folio title-block value differs between folios.
        PerFolioValueDiffers { member, name, distinct, list } = "qet-per-folio-value-differs",
        /// A folio label is used by an earlier diagram.
        FolioKeptAsFound { folio } = "qet-folio-kept-as-found",
        /// Folios use QET's default folio label `%id/%total`.
        DefaultFolioLabel { count, example } = "qet-default-folio-label",
        /// The project property `savedfilepath` is dropped.
        SavedFilePathDropped = "qet-saved-file-path-dropped",
        /// A top-level element of the project is not imported.
        TopLevelNotImported { name, count } = "qet-top-level-not-imported",
        /// Cross-reference formulas of a master type differ from the others'.
        XrefOwnFormulas { kind, own_master, own_slave, master, slave } = "qet-xref-own-formulas",
        /// A master type shows its contacts as a cross in QET.
        XrefDisplayCross { kind } = "qet-xref-display-cross",
        /// A master type prints its cross-reference at the folio's bottom in QET.
        XrefSnapBottom { kind } = "qet-xref-snap-bottom",
        /// A slave type prints its master's position beside the label in QET.
        XrefSlavePosition { kind } = "qet-xref-slave-position",
        /// A contact prefix of a master type is not printed.
        XrefPrefixNotPrinted { kind, contact, text } = "qet-xref-prefix-not-printed",
        /// Masters list their contacts with another format than the folio-report format.
        XrefMastersFormat { master, report } = "qet-xref-masters-format",
        /// Cross-references use QET's folio-index variable `%f`.
        XrefFolioIndex { value } = "qet-xref-folio-index",
        /// An element is skipped: bad position.
        ElementBadPosition = "qet-element-bad-position",
        /// An element's orientation is invalid: 0 is used.
        OrientationInvalid { value } = "qet-orientation-invalid",
        /// A conductor's segment is dropped: bad length.
        SegmentBadLength = "qet-segment-bad-length",
        /// A collection category is skipped: its path is too long.
        CollectionCategoryPathLong = "qet-collection-category-path-long",
        /// A collection element is skipped: its path is too long.
        CollectionElementPathLong = "qet-collection-element-path-long",
        /// A collection element has no definition.
        CollectionElementNoDefinition = "qet-collection-element-no-definition",
        // Strips, tables, wires.
        /// Terminal elements without a strip header continue the strip of the folio before.
        TerminalsContinueStrip { count, strip } = "qet-terminals-continue-strip",
        /// Terminal elements without a strip header or a label prefix are inferred as one strip.
        TerminalsInferredStrip { count, folio } = "qet-terminals-inferred-strip",
        /// A strip is drawn in several segments with one designation.
        StripSegments { count } = "qet-strip-segments",
        /// Terminals of a strip without a usable designation are numbered by sequence.
        TerminalsNumberedBySequence { count } = "qet-terminals-numbered-by-sequence",
        /// A table with its own query is not imported.
        TableOwnQuery = "qet-table-own-query",
        /// QET's tables are imported as report blocks in EW's table style.
        TablesAsReportBlocks = "qet-tables-as-report-blocks",
        /// A table without a usable position and size is not imported.
        TableNoPosition = "qet-table-no-position",
        /// A table continues the table of an earlier folio: only that one is drawn.
        TableContinues { folio } = "qet-table-continues",
        /// A table that continues no table of the project is not imported.
        TableOrphan = "qet-table-orphan",
        // Borders and title blocks.
        /// A border has a count or size the importer does not take: QET's default is kept.
        BorderDefaults = "qet-border-defaults",
        /// A title block QET draws at the right of the border is drawn below it.
        TitleBlockBelow = "qet-title-block-below",
        /// A title-block template the diagram names is not in the project.
        TitleBlockTemplateMissing { name } = "qet-title-block-template-missing",
        /// A border that hides only its column or only its row header shows both.
        BorderHeadersShown = "qet-border-headers-shown",
        /// A title-block variable names a local file path and prints nothing.
        TitleBlockPathVariable { name } = "qet-title-block-path-variable",
        /// The grid of a title-block template is not understood.
        TitleBlockGridBad { template } = "qet-title-block-grid-bad",
        /// A cell outside the grid of a title-block template is not drawn.
        TitleBlockCellOutside { template } = "qet-title-block-cell-outside",
        /// A title-block logo is not imported (`logo_reason`: `no-logo`, `storage`, `too-large`, `refused`, `no-size` or
        /// `geometry`).
        LogoNotImported { logo, logo_reason } = "qet-logo-not-imported",
        /// An element is dropped, with the reason (`drop_reason`: `builtin-fndef`, `cable-or-fndef`, `master-or-fndef`, `ip-fndef` or
        /// `terminal-builtin-fndef`).
        ElementDropped { drop_reason } = "qet-element-dropped",
        /// The names of the two ends of a folio-report pair differ.
        FolioReportNamesDiffer { source, target, pair } = "qet-folio-report-names-differ",
        /// A folio report linked to no other report shares its name with others.
        FolioReportSharesName { name, named } = "qet-folio-report-shares-name",
        /// An interruption-point name has several explicit QET pairs.
        IpNameExplicitPairs { name, count } = "qet-ip-name-explicit-pairs",
        /// A folio report has several terminals.
        FolioReportTerminals { count } = "qet-folio-report-terminals",
        /// Folio-report names were synthesised.
        FolioReportNamesSynthesised { count, folio } = "qet-folio-report-names-synthesised",
        /// A conductor is dropped: an end does not resolve (`which` is 1 or 2; `end_reason`: `no-cp`, `not-imported`,
        /// `terminal-not-found`, `terminal-not-specified`, `element-not-found`, `terminal-id-not-found` or
        /// `nothing-named`).
        ConductorDropped { which, end_reason } = "qet-conductor-dropped",
        /// A conductor is dropped: both ends resolve to the same connection point.
        ConductorSameCp = "qet-conductor-same-cp",
        /// A conductor end names an element UUID repeated on its folio: bound to the first copy.
        ConductorEndRepeated { which } = "qet-conductor-end-repeated",
        /// A conductor's wire number is no identifier: kept as text.
        WireNumberKept { value } = "qet-wire-number-kept",
        /// A property of conductors is kept as text.
        ConductorFieldKept { name, count, distinct } = "qet-conductor-field-kept",
        /// A junction's wiring is assumed to be a star.
        JunctionStar = "qet-junction-star",
        /// A wire is left unrouted (`route_reason`: `no-position`, `direction-unknown`, `out-of-range`, `slanted`,
        /// `off-grid` or `overlap`).
        WireUnrouted { route_reason } = "qet-wire-unrouted",
        /// A conductor's stored path is not kept: QET's automatic path is used (`route_reason` as for
        /// [`QetSay::WireUnrouted`]).
        WireStoredPathNotKept { route_reason } = "qet-wire-stored-path-not-kept",
        /// A folder of an element collection is below the deepest folder read (`path` inside the collection).
        CollectionTooDeep { path, depth } = "qet-collection-too-deep",
        /// A file of an element collection is larger than an element definition may be.
        CollectionTooLarge { path, limit } = "qet-collection-too-large",
        /// A file of an element collection is no UTF-8 text.
        CollectionNotUtf8 { path } = "qet-collection-not-utf8",
        /// A file of an element collection is not converted (`reason` is the reader's own text).
        CollectionNotConverted { path, reason } = "qet-collection-not-converted",
        /// A file of an element collection holds the same element as an earlier file: kept once.
        CollectionElementTwice { path } = "qet-collection-element-twice",
    }

    /// The findings of the EPLAN imports (EW-IMP-201 to 207): the Data Portal parts files (EDZ, part XML) and the
    /// report spreadsheets. A designation or a name is the source's own.
    pub enum EplanSay {
        /// The Data Portal terms notice was shown before an EDZ import (EW-IMP-201).
        TermsNoticeShown = "eplan-terms-notice-shown",
        /// A part's function definition is not in the function-definition table: its pins are generic.
        FnDefNotMapped { definition, part } = "eplan-fndef-not-mapped",
        /// The EDZ is a ZIP archive, not a 7-Zip archive.
        EdzIsZip = "eplan-edz-is-zip",
        /// 3D model files of an EDZ are ignored.
        EdzModelsIgnored { count } = "eplan-edz-models-ignored",
        /// Other members of an EDZ are not read.
        EdzMembersIgnored { count } = "eplan-edz-members-ignored",
        /// Lengths in another unit are converted to nanometres.
        LengthUnitConverted { file_unit } = "eplan-length-unit-converted",
        /// A part has more pins than one part or one file may have.
        PartPinsLimit { part, skipped } = "eplan-part-pins-limit",
        /// A part's identifier (`ident`: `type-number` or `order-number`) is not valid and is left out.
        PartIdentNotValid { ident, value, part } = "eplan-part-ident-not-valid",
        /// A language of a part's description is not a language and a text.
        PartDescriptionLanguage { value, part } = "eplan-part-description-language",
        /// A part's length (`dimension`: `width`, `height` ...) is not a length and is left out.
        PartLengthBad { dimension, value, part } = "eplan-part-length-bad",
        /// A free property of a part has no usable name.
        PartFreePropertyName { name, part } = "eplan-part-free-property-name",
        /// A free property of a part is given twice.
        PartFreePropertyTwice { name, part } = "eplan-part-free-property-twice",
        /// A part has several variants: the first gives the pins.
        PartVariants { part, count } = "eplan-part-variants",
        /// A part has drilling positions, which are not imported yet.
        PartDrilling { part, count } = "eplan-part-drilling",
        /// A part's picture is not imported.
        PartPicture { part } = "eplan-part-picture",
        /// The terminal level of a report row is no number.
        LevelNotNumber { level, end } = "eplan-level-not-number",
        /// A column the map names is not in the report table.
        ReportColumnMissing { header, member } = "eplan-report-column-missing",
        /// A column of the report table is not mapped.
        ReportColumnUnmapped { header } = "eplan-report-column-unmapped",
        /// A designation of a report row is no designation.
        NotDesignation { value } = "eplan-not-designation",
        /// A designation is listed twice.
        ListedTwice { value } = "eplan-listed-twice",
        /// A row names no strip and terminal.
        NotStripAndTerminal { value } = "eplan-not-strip-and-terminal",
        /// A level of a terminal is folded into one multi-level terminal.
        LevelFolded { terminal, level } = "eplan-level-folded",
        /// A terminal is one multi-level terminal (`levels` joined by commas).
        MultiLevelTerminal { terminal, levels } = "eplan-multi-level-terminal",
        /// An end of a connection is no terminal of the list.
        ConnectionEndNotTerminal { from, to } = "eplan-connection-end-not-terminal",
        /// A connection runs from a terminal to itself.
        ConnectionToItself { value } = "eplan-connection-to-itself",
        /// The sides a connection joins are assumed.
        ConnectionSidesAssumed = "eplan-connection-sides-assumed",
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
        RejectUnitUnknown { column, order_unit } = "catalog-reject-unit-unknown",
        /// A GTIN cell is not 8, 12, 13 or 14 digits.
        RejectGtin { column, value } = "catalog-reject-gtin",
        /// A technical value has a unit the format does not know.
        RejectTechUnit { column, value, symbol } = "catalog-reject-tech-unit",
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
