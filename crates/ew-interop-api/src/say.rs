// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What an import finding says, as data (doc 14 §2.4): a message kind and its named arguments.
//!
//! An importer writes no sentence. It names what happened by a variant of its own enum ([`QetSay`], [`EplanSay`],
//! [`DxfSay`], [`TablesSay`], [`CatalogSay`]) whose fields are the arguments, each of a type that says what it is ([`ArgType`]):
//! a number or a value of the source file (a name, a path inside the source, a value as typed: [`Datum`]), a word of the
//! program (a unit, a reason: a [`Word`]), a refusal nested in the finding (a [`Say`]), a member of a column map
//! ([`PartMember`]) or the text a library said of an error ([`ReaderSaid`]); a bare string is none of them.
//! The program words the finding in the reader's language when it shows or prints it, from the kind and the
//! arguments alone: the importer crates are permissive and hold no text of the program's.
//!
//! [`Say`] is the one form that a [`crate::ReportEntry`] carries and that an import run stores (`kind` and `args`
//! of `ew_schema::RunEntry`). Every kind is declared once, in this file, with the names of its arguments:
//! [`Say::kinds`] lists them, so that the texts of the program can be checked against the declaration.

use std::collections::BTreeMap;

pub use ew_schema::{RunArg as Arg, RunLeaf, RunSay};

/// What an argument of a message kind is, which decides how the program words it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArgClass {
    /// A number, or text taken from the source file ([`FromSource`]): shown as it is.
    Data,
    /// The text of a library's error ([`ReaderSaid`]): shown as it is, the one place English may stand.
    Reader,
    /// A message kind of its own ([`Say`]): worded as the outer one is.
    Nested,
    /// A member of a column map ([`PartMember`], [`ReportMember`]): worded by the one text of that member, which the
    /// mapping form shows as well.
    Member,
    /// A word of the program (a value of a [`Word`] type): worded by its text in the reader's language.
    Word,
    /// A size in bytes ([`Bytes`]): worded as a size in the reader's language ("32 MiB").
    Size,
    /// A name in several languages ([`Named`]): shown in the reader's language.
    Named,
}

/// The type of an argument of a message kind. An argument is one of: a number or text taken from the file ([`Datum`]),
/// a library's own text ([`ReaderSaid`]), a nested [`Say`], a member of a column map or a word of the program (a value of
/// a [`Word`] type). A bare `String` is none of them, so it cannot be an argument.
///
/// No type can tell prose from data, so none claims to: text enters an argument by three named constructors only, the
/// text exactly as the source file has it ([`Datum::from_file`]), a value the importer made itself
/// ([`Datum::from_importer`]) and the text a library said ([`ReaderSaid::of`]), and a reader of a diff sees the claim
/// at the call site. A sentence of the program does not become an argument by a
/// conversion, and an importer cannot hand one over in place of a refusal it nests (a [`Say`], which the program words)
/// nor English text in place of a word:
///
/// ```compile_fail
/// let _ = ew_interop_api::QetSay::DefinitionRefused { reason: "arc filling not supported".into() };
/// ```
///
/// ```compile_fail
/// let _ = ew_interop_api::QetSay::ImageRefused { image_why: "not an image" };
/// ```
///
/// ```compile_fail
/// let _: ew_interop_api::Datum = format!("arc filling is not supported").into();
/// ```
pub trait ArgType {
    /// How the program words an argument of this type.
    const CLASS: ArgClass;
    /// The name of the argument a word type is the value of (empty for the others).
    const NAME: &'static str = "";
    /// The argument as it is stored.
    fn arg(self) -> Arg;
}

/// Text taken from the source file (a name, a value as typed, a path inside the archive): what a person wrote, which no
/// language changes; or a value the importer made itself (a number it computed, a letter it gives). It enters an
/// argument by [`Datum::from_file`] or [`Datum::from_importer`] and by nothing else, so that a reader of a diff sees at
/// the call site the claim whose value it is.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FromSource(String);

/// A number or text taken from the file: the default type of an argument. A number converts (`From`); a text enters only by
/// [`Datum::from_file`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Datum {
    /// A count, a line, a limit.
    Number(u64),
    /// Text taken from the file.
    Text(FromSource),
}

impl Datum {
    /// The text `text` exactly as the source file has it: a name, a path inside the source, a value as typed. Nothing
    /// the program wrote is passed here.
    pub fn from_file(text: impl AsRef<str>) -> Datum {
        Datum::Text(FromSource(text.as_ref().to_owned()))
    }

    /// A value the importer made itself, not text of the file: a number it computed (how far it moved a point, a
    /// scaling factor; a text formats it by `DECIMAL`), the letter it gives where the file has none. Shown as it is,
    /// as a value of the file is; no word or sentence of the program is passed here.
    pub fn from_importer(value: impl std::fmt::Display) -> Datum {
        Datum::Text(FromSource(value.to_string()))
    }
}

macro_rules! numbers {
    ($($t:ty),+) => {$(
        impl From<$t> for Datum {
            fn from(n: $t) -> Datum {
                Datum::Number(u64::try_from(n).unwrap_or(u64::MAX))
            }
        }
    )+};
}

numbers!(u64, u32, u16, u8, usize, i32, i64);

impl ArgType for Datum {
    const CLASS: ArgClass = ArgClass::Data;
    fn arg(self) -> Arg {
        match self {
            Datum::Number(n) => Arg::Number(n),
            Datum::Text(FromSource(text)) => Arg::Text(text),
        }
    }
}

/// A size in bytes (a file's, a limit's): stored as a number, worded as a size ("32 MiB"), never as a bare number of
/// bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bytes(pub u64);

impl<N: TryInto<u64>> From<N> for Bytes {
    fn from(n: N) -> Bytes {
        Bytes(n.try_into().unwrap_or(u64::MAX))
    }
}

impl ArgType for Bytes {
    const CLASS: ArgClass = ArgClass::Size;
    fn arg(self) -> Arg {
        Arg::Number(self.0)
    }
}

/// The text a library says of an error it met (a parser's, a decoder's, the operating system's): the one place English
/// may still stand in an argument, shown as it is. There is no conversion from a string: it is named where it is made.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ReaderSaid(String);

impl ReaderSaid {
    /// What a library said.
    pub fn of(text: impl Into<String>) -> ReaderSaid {
        ReaderSaid(text.into())
    }
}

impl ArgType for ReaderSaid {
    const CLASS: ArgClass = ArgClass::Reader;
    fn arg(self) -> Arg {
        Arg::Text(self.0)
    }
}

/// A member of a part, by the name its own type gives it (`manufacturer`, `tech_data.rated_current`): the type of the
/// importer that reads the map implements this, so that a name is made from the member and never from prose.
pub trait MemberName {
    /// The member's name, as the program's own text for the member (`ew_derive::part_fields::member_text`) keys it.
    fn member_name(&self) -> String;
}

/// A member of a part that a column of a parts table maps to, which the program words as the mapping form words it (the
/// one text of that member, in the reader's language).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct PartMember(String);

impl PartMember {
    /// The member `member`, named by its own type.
    pub fn of(member: &impl MemberName) -> PartMember {
        PartMember(member.member_name())
    }
}

impl ArgType for PartMember {
    const CLASS: ArgClass = ArgClass::Member;
    const NAME: &'static str = "member";
    fn arg(self) -> Arg {
        Arg::Text(self.0)
    }
}

/// A member of an EPLAN report that a column of a report maps to, by the name of the program's own table of the members
/// of a report (a `&'static str` of that table, never text read from a file).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ReportMember(&'static str);

impl ReportMember {
    /// The member `name` of a report's table of members.
    pub fn of(name: &'static str) -> ReportMember {
        ReportMember(name)
    }
}

impl ArgType for ReportMember {
    const CLASS: ArgClass = ArgClass::Member;
    const NAME: &'static str = "report_member";
    fn arg(self) -> Arg {
        Arg::Text(self.0.to_owned())
    }
}

/// A name in several languages: a piece of a part by its function and its pins, what is attached to a pin. The host that
/// holds the names makes it (an importer has none), so there is no conversion from a string.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Named(String);

impl Named {
    /// The name `name` in each of its languages.
    pub fn of(name: &ew_mltext::MlText) -> Named {
        Named(serde_json::to_string(name).unwrap_or_default())
    }

    /// The name an argument stores as `text`.
    pub fn read(text: &str) -> Option<ew_mltext::MlText> {
        serde_json::from_str(text).ok()
    }
}

impl ArgType for Named {
    const CLASS: ArgClass = ArgClass::Named;
    fn arg(self) -> Arg {
        Arg::Text(self.0)
    }
}

/// What a finding says: the name of its message kind and its arguments by name, in the order the kind declares them.
///
/// ```
/// use ew_interop_api::{Datum, DxfSay, Say};
///
/// let say = Say::from(DxfSay::DwgConverted { name: Datum::from_file("plan.dwg") });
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

impl ArgType for Say {
    const CLASS: ArgClass = ArgClass::Nested;
    fn arg(self) -> Arg {
        let (kind, args) = self.stored();
        let args = args.iter().map(|(n, a)| (n.clone(), RunLeaf::of(a))).collect();
        Arg::Say(Box::new(RunSay { kind, args }))
    }
}

/// The kind and its arguments in one line (`tables-unknown: what=part, value=P1`), for a log and a test: **never shown
/// to a person**; a person reads the program's words for it (`ew_checks::rules::imp::import_text`).
impl std::fmt::Display for Say {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind)?;
        for (i, (name, arg)) in self.args.iter().enumerate() {
            f.write_str(if i == 0 { ": " } else { ", " })?;
            write!(f, "{name}=")?;
            fmt_arg(f, arg)?;
        }
        Ok(())
    }
}

fn fmt_arg(f: &mut std::fmt::Formatter<'_>, arg: &Arg) -> std::fmt::Result {
    match arg {
        Arg::Number(n) => write!(f, "{n}"),
        Arg::Text(t) => f.write_str(t),
        Arg::Say(s) => {
            write!(f, "({}", s.kind)?;
            for (i, (name, arg)) in s.args.iter().enumerate() {
                f.write_str(if i == 0 { ": " } else { ", " })?;
                match arg {
                    RunLeaf::Number(n) => write!(f, "{name}={n}")?,
                    RunLeaf::Text(t) => write!(f, "{name}={t}")?,
                }
            }
            f.write_str(")")
        }
    }
}

impl Say {
    /// Every message kind with its arguments and what each is, in declaration order.
    pub fn kinds() -> impl Iterator<Item = (&'static str, &'static [(&'static str, ArgClass)])> {
        KINDS.iter().copied()
    }

    /// What the argument `name` of the kind `kind` is.
    pub fn arg_class(kind: &str, name: &str) -> Option<ArgClass> {
        let (_, spec) = KINDS.iter().find(|(k, _)| *k == kind)?;
        spec.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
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
        let (kind, spec) = KINDS.iter().find(|(k, _)| *k == kind)?;
        Some(Say {
            kind,
            args: spec
                .iter()
                .map(|(n, _)| {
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
    /// A reference to a record of kind `what` that does not exist.
    pub fn unknown(what: Thing, value: impl AsRef<str>) -> TablesSay {
        TablesSay::Unknown {
            what,
            value: Datum::from_file(value.as_ref()),
        }
    }

    /// As [`TablesSay::unknown`], for a value in column `column`.
    pub fn unknown_in(what: Thing, value: impl AsRef<str>, column: &str) -> TablesSay {
        TablesSay::UnknownIn {
            what,
            value: Datum::from_file(value.as_ref()),
            column: Datum::from_file(column),
        }
    }
}

/// A word of the program an importer hands over as the value of an argument: a value of an enum whose every variant has
/// its text in both languages (`import-word-<argument>-<word>`), so that a word without its words cannot be said. The
/// argument names the type; the program words the stored name in the reader's language.
pub trait Word: Copy + 'static {
    /// The name of the argument this type is the value of.
    const ARG: &'static str;
    /// Every word of the type that has a text of its own.
    const ALL: &'static [Self];
    /// The name a run stores for the word.
    fn stored(self) -> &'static str;
}

/// Whether two names are the same (`==` on `&str` is no `const fn`).
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Declares the words of the program an importer names by an argument: per enum the argument it is the value of and
/// the stored name of each variant; [`words`] lists them all.
macro_rules! words {
    ($(
        $(#[$meta:meta])*
        pub enum $name:ident ($arg:literal) {
            $( $(#[$vmeta:meta])* $variant:ident = $stored:literal, )+
        }
    )+) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum $name { $( $(#[$vmeta])* $variant ),+ }

            impl Word for $name {
                const ARG: &'static str = $arg;
                const ALL: &'static [$name] = &[ $($name::$variant),+ ];
                fn stored(self) -> &'static str {
                    match self { $( $name::$variant => $stored ),+ }
                }
            }

            impl ArgType for $name {
                const CLASS: ArgClass = ArgClass::Word;
                const NAME: &'static str = $arg;
                fn arg(self) -> Arg {
                    Arg::Text(Word::stored(self).to_owned())
                }
            }
        )+

        /// Every word of the program an importer hands over, as (argument, stored name): the words a text must have in
        /// both languages. A record kind named by [`Thing::Record`] has its name in the program's record words.
        pub fn words() -> Vec<(&'static str, &'static str)> {
            let mut all: Vec<(&'static str, &'static str)> = Vec::new();
            $( all.extend(<$name as Word>::ALL.iter().map(|w| (<$name as Word>::ARG, w.stored()))); )+
            all.extend(<Thing as Word>::ALL.iter().map(|w| (<Thing as Word>::ARG, w.stored())));
            all
        }
    };
}

/// What a finding or a refusal names a record or a thing of the source as: a kind of record of the format, which the
/// program names as it names it everywhere, or one of the few things that are no record.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Thing {
    /// A kind of record.
    Record(ew_schema::Kind),
    /// A parent row.
    Parent,
    /// A terminal of a strip.
    Terminal,
    /// An interruption point.
    InterruptionPoint,
    /// A location.
    Location,
    /// A party.
    Party,
}

impl Thing {
    /// A device.
    pub const DEVICE: Thing = Thing::Record(ew_schema::Kind::Device);
    /// A part.
    pub const PART: Thing = Thing::Record(ew_schema::Kind::Part);
    /// A function.
    pub const FUNCTION: Thing = Thing::Record(ew_schema::Kind::Function);
    /// A page.
    pub const PAGE: Thing = Thing::Record(ew_schema::Kind::Page);
    /// A symbol.
    pub const SYMBOL: Thing = Thing::Record(ew_schema::Kind::Symbol);
    /// A conductor.
    pub const CONDUCTOR: Thing = Thing::Record(ew_schema::Kind::Conductor);
    /// A connection.
    pub const CONNECTION: Thing = Thing::Record(ew_schema::Kind::Connection);
    /// A function definition.
    pub const FNDEF: Thing = Thing::Record(ew_schema::Kind::Fndef);
    /// An enclosure.
    pub const ENCLOSURE: Thing = Thing::Record(ew_schema::Kind::Enclosure);
    /// A carrier.
    pub const CARRIER: Thing = Thing::Record(ew_schema::Kind::Carrier);
    /// A junction.
    pub const JUNCTION: Thing = Thing::Record(ew_schema::Kind::Junction);
    /// A section.
    pub const SECTION: Thing = Thing::Record(ew_schema::Kind::Section);
    /// A form.
    pub const FORM: Thing = Thing::Record(ew_schema::Kind::Form);
    /// A structure node.
    pub const STRUCTURE_NODE: Thing = Thing::Record(ew_schema::Kind::StructureNode);
    /// A layout space.
    pub const LAYOUT_SPACE: Thing = Thing::Record(ew_schema::Kind::LayoutSpace);
    /// A logical net.
    pub const LOGICAL_NET: Thing = Thing::Record(ew_schema::Kind::LogicalNet);
    /// A physical net.
    pub const PHYSICAL_NET: Thing = Thing::Record(ew_schema::Kind::PhysicalNet);
    /// A PLC configuration project.
    pub const CONFIGURATION_PROJECT: Thing = Thing::Record(ew_schema::Kind::PlcConfigProject);
    /// An external reference.
    pub const EXTERNAL_REFERENCE: Thing = Thing::Record(ew_schema::Kind::ExternalRef);
}

impl Word for Thing {
    const ARG: &'static str = "what";
    /// The things that are no record: a record's name is the program's own ([`ew_schema::Kind`]).
    const ALL: &'static [Thing] = &[
        Thing::Parent,
        Thing::Terminal,
        Thing::InterruptionPoint,
        Thing::Location,
        Thing::Party,
    ];
    fn stored(self) -> &'static str {
        match self {
            Thing::Record(kind) => kind.name(),
            Thing::Parent => "parent",
            Thing::Terminal => "terminal",
            Thing::InterruptionPoint => "interruption-point",
            Thing::Location => "location",
            Thing::Party => "party",
        }
    }
}

impl ArgType for Thing {
    const CLASS: ArgClass = ArgClass::Word;
    const NAME: &'static str = "what";
    fn arg(self) -> Arg {
        Arg::Text(Word::stored(self).to_owned())
    }
}

words! {
    /// What a per-folio value of a QElectroTech project belongs to.
    pub enum PropertySet("property_set") {
        /// The title block.
        TitleBlock = "title-block",
        /// A folio property.
        FolioProperty = "folio-property",
    }

    /// What is wrong with a decimal cell of a table.
    pub enum NumberWhy("number_why") {
        /// Not a well-formed decimal.
        Malformed = "malformed",
        /// Well-formed, but not in the canonical form.
        NotCanonical = "not-canonical",
        /// Outside the range of the format.
        OutOfRange = "out-of-range",
        /// Another reason.
        Other = "other",
    }
    /// What is wrong with a colour cell of a table.
    pub enum ColourWhy("colour_why") {
        /// A colour has one or two codes, not none or more.
        Count = "count",
        /// A company colour code is one of the IEC 60757 codes.
        CompanyCodeIsIec = "company-code-is-iec",
        /// Another reason.
        Other = "other",
    }
    /// Why an image of a QElectroTech project is not taken.
    pub enum ImageWhy("image_why") {
        /// Not an SVG, PNG or JPEG file.
        UnknownFormat = "unknown-format",
        /// Larger than an image may be.
        TooLarge = "too-large",
        /// An SVG file with more elements than are read.
        TooManyNodes = "too-many-nodes",
        /// A raster image with more pixels than a drawing can show.
        TooManyPixels = "too-many-pixels",
        /// The header of a PNG or JPEG file is cut short or damaged.
        Damaged = "damaged",
        /// The picture's text is not base64.
        NotBase64 = "not-base64",
        /// An SVG file with content that is refused before any reader sees it.
        UnsafeSvg = "unsafe-svg",
    }
    /// Why an identifier is refused.
    pub enum IdentWhy("ident_why") {
        /// The text is not in Unicode Normalization Form C.
        NotNfc = "not-nfc",
        /// The identifier is empty.
        Empty = "empty",
        /// The identifier has leading or trailing white space.
        SurroundingWhitespace = "surrounding-whitespace",
        /// The identifier contains a control character.
        ControlCharacter = "control-character",
        /// Another reason.
        Other = "other",
    }
    /// How a batch breaks the importer contract.
    pub enum Breach("breach") {
        /// Two records share one identity.
        SharedIdentity = "shared-identity",
        /// A record's identity does not follow from its source key.
        IdentityNotFromKey = "identity-not-from-key",
        /// A record names another import.
        OtherLineage = "other-lineage",
        /// The records are out of order.
        OutOfOrder = "out-of-order",
    }
    /// Why the name of an archive entry is refused.
    pub enum ArchiveNameWhy("name_why") {
        /// The name is empty.
        Empty = "empty",
        /// The name leads out of the archive.
        ParentSegment = "parent-segment",
        /// The name is an absolute path.
        Absolute = "absolute",
        /// The name contains a backslash.
        Backslash = "backslash",
        /// The name contains a colon.
        Colon = "colon",
        /// The name contains a control character.
        Control = "control",
        /// The name has an empty or `.` segment.
        EmptySegment = "empty-segment",
        /// The name is longer than the reader takes.
        TooLong = "too-long",
        /// The entry is a folder, where a file belongs.
        Directory = "directory",
        /// The name is both a file and the folder of another entry.
        FileAndDirectory = "file-and-directory",
        /// The name contains a character Windows does not allow in a file name.
        WindowsCharacter = "windows-character",
        /// A segment of the name ends with a dot or a space.
        TrailingDot = "trailing-dot",
        /// A segment of the name is a Windows device name.
        DeviceName = "device-name",
    }
    /// A length unit a drawing is read in.
    pub enum LengthUnit("unit") {
        /// Micrometres.
        Micrometre = "um",
        /// Millimetres.
        Millimetre = "mm",
        /// Centimetres.
        Centimetre = "cm",
        /// Decimetres.
        Decimetre = "dm",
        /// Metres.
        Metre = "m",
        /// Inches.
        Inch = "in",
        /// Feet.
        Foot = "ft",
        /// Yards.
        Yard = "yd",
    }
    /// Why a decimal value of a QET attribute is out of use.
    pub enum DecimalWhy("why") {
        /// Not a decimal number.
        Syntax = "syntax",
        /// More significant digits than are read.
        TooLong = "too-long",
        /// Outside the range of the format.
        OutOfRange = "out-of-range",
    }
    /// Why a conductor's wire is left without its route.
    pub enum RouteReason("route_reason") {
        /// An end has no position on the page.
        NoPosition = "no-position",
        /// The direction of a terminal is unknown.
        DirectionUnknown = "direction-unknown",
        /// A coordinate is out of range.
        OutOfRange = "out-of-range",
        /// A segment is neither horizontal nor vertical.
        Slanted = "slanted",
        /// A corner is off the grid.
        OffGrid = "off-grid",
        /// A segment runs over another.
        Overlap = "overlap",
    }
    /// Why an end of a conductor does not resolve.
    pub enum EndReason("end_reason") {
        /// The terminal maps to no connection point.
        NoCp = "no-cp",
        /// The element was not imported.
        NotImported = "not-imported",
        /// The terminal was not found.
        TerminalNotFound = "terminal-not-found",
        /// The terminal is not specified.
        TerminalNotSpecified = "terminal-not-specified",
        /// The element was not found.
        ElementNotFound = "element-not-found",
        /// The terminal id was not found.
        TerminalIdNotFound = "terminal-id-not-found",
        /// The terminal id does not belong to the element.
        TerminalIdNotOfElement = "terminal-id-not-of-element",
        /// Neither an element nor a terminal id is named.
        NothingNamed = "nothing-named",
    }
    /// Why an element is dropped.
    pub enum DropReason("drop_reason") {
        /// The definition references a built-in function definition.
        BuiltinFndef = "builtin-fndef",
        /// Its cable or its function definition was not imported.
        CableOrFndef = "cable-or-fndef",
        /// Its master or its function definition was not imported.
        MasterOrFndef = "master-or-fndef",
        /// A folio report needs the built-in interruption point.
        IpFndef = "ip-fndef",
        /// The terminal definition references a built-in function definition.
        TerminalBuiltinFndef = "terminal-builtin-fndef",
    }
    /// Why a title-block logo is not imported.
    pub enum LogoReason("logo_reason") {
        /// The template has no such logo.
        NoLogo = "no-logo",
        /// A logo stored in a way that is not read.
        Storage = "storage",
        /// The file is larger than the limit.
        TooLarge = "too-large",
        /// The file is no image that is read.
        Refused = "refused",
        /// The image has no size of its own.
        NoSize = "no-size",
        /// The logo does not fit its cell.
        Geometry = "geometry",
    }
    /// A dimension of a part.
    pub enum Dimension("dimension") {
        /// Width.
        Width = "width",
        /// Height.
        Height = "height",
        /// Depth.
        Depth = "depth",
    }
    /// An identifier of a part.
    pub enum PartIdent("ident") {
        /// The type number.
        TypeNumber = "type-number",
        /// The order number.
        OrderNumber = "order-number",
    }
    /// The role of a function in its device.
    pub enum Role("role") {
        /// The main function.
        Main = "main",
        /// An auxiliary function.
        Aux = "aux",
    }
    /// The direction of an interruption point.
    pub enum Direction("direction") {
        /// The target.
        Target = "target",
        /// The source.
        Source = "source",
    }
    /// The arrow an interruption point is drawn with.
    pub enum Arrow("arrow") {
        /// Incoming.
        Incoming = "incoming",
        /// Outgoing.
        Outgoing = "outgoing",
    }
    /// The rows of a table a parent chain runs through.
    pub enum TableRows("rows") {
        /// The devices.
        Devices = "devices",
        /// The structure.
        Structure = "structure",
    }
    /// What a limit of an import bounds.
    pub enum LimitWhat("limit_what") {
        /// The size of the input.
        InputSize = "input-size",
        /// The depth of the XML.
        XmlDepth = "xml-depth",
        /// The number of XML nodes.
        XmlNodeCount = "xml-node-count",
        /// The size of an XML attribute value.
        XmlAttributeSize = "xml-attribute-size",
        /// The attributes of one XML element.
        XmlAttributesPerElement = "xml-attributes-per-element",
        /// The number of XML attributes.
        XmlAttributeCount = "xml-attribute-count",
        /// The work the XML attributes cost.
        XmlAttributeWork = "xml-attribute-work",
        /// The size of an XML text node.
        XmlTextNode = "xml-text-node",
        /// The markup characters of the XML.
        XmlMarkupCharacters = "xml-markup-characters",
        /// The terminals of an element definition.
        TerminalsPerDefinition = "terminals-per-definition",
        /// The length of a string of a DXF file.
        DxfStringLength = "dxf-string-length",
        /// The memory budget of a DXF file.
        DxfMemoryBudget = "dxf-memory-budget",
        /// The length of a line of a DXF file.
        DxfLineLength = "dxf-line-length",
        /// The shapes the blocks of a DXF file expand to.
        DxfBlockExpansion = "dxf-block-expansion",
        /// The table files of an import.
        TableFiles = "table-files",
        /// The expanded size of an archive.
        ExpandedArchiveSize = "expanded-archive-size",
        /// The entries of an archive.
        ArchiveEntryCount = "archive-entry-count",
        /// The size of an archive entry.
        ArchiveEntrySize = "archive-entry-size",
        /// The expansion ratio of an archive entry.
        ArchiveEntryExpansionRatio = "archive-entry-expansion-ratio",
        /// The unpacked size of a workbook.
        UnpackedWorkbookSize = "unpacked-workbook-size",
        /// The number of shared strings of a workbook.
        SharedStringCount = "shared-string-count",
        /// The size of the shared strings of a workbook.
        SharedStringsSize = "shared-strings-size",
        /// The size of one shared string.
        SharedStringSize = "shared-string-size",
        /// The size of the text of a cell.
        CellTextSize = "cell-text-size",
        /// The rows of a table.
        RowCount = "row-count",
        /// The columns of a table.
        ColumnCount = "column-count",
        /// The cells of a table.
        CellCount = "cell-count",
        /// The size of a cell.
        CellSize = "cell-size",
        /// The size of a file.
        FileSize = "file-size",
        /// The unpacked size of an archive entry.
        UnpackedSize = "unpacked-size",
        /// The parts of a part file.
        Parts = "parts",
        /// The input files of an import.
        InputFileCount = "input-file-count",
        /// The expanded size of the input.
        ExpandedInputSize = "expanded-input-size",
        /// The size of an archive.
        ArchiveSize = "archive-size",
        /// The size of a collection.
        CollectionSize = "collection-size",
        /// The files of a collection.
        CollectionFiles = "collection-files",
        /// The graphics and connection points of one symbol.
        SymbolGraphics = "symbol-graphics",
        /// The graphics and connection points of one read, all its symbols together.
        ReadGraphics = "read-graphics",
        /// The symbols of one read.
        Symbols = "symbols",
    }
}

/// What kind of number a limit of an import is, which decides its form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LimitForm {
    /// A size in bytes ("32 MiB").
    Size,
    /// A count of things or levels ("20 000").
    Count,
    /// A ratio to one ("200 : 1").
    Ratio,
}

impl LimitWhat {
    /// What kind of number the limit is: a size in bytes, a ratio to one, else a count of things or levels.
    pub fn form(self) -> LimitForm {
        use LimitWhat as L;
        match self {
            L::InputSize
            | L::XmlAttributeSize
            | L::XmlTextNode
            | L::DxfStringLength
            | L::DxfMemoryBudget
            | L::DxfLineLength
            | L::ExpandedArchiveSize
            | L::ArchiveEntrySize
            | L::UnpackedWorkbookSize
            | L::SharedStringsSize
            | L::SharedStringSize
            | L::CellTextSize
            | L::CellSize
            | L::FileSize
            | L::UnpackedSize
            | L::ExpandedInputSize
            | L::ArchiveSize
            | L::CollectionSize => LimitForm::Size,
            L::ArchiveEntryExpansionRatio => LimitForm::Ratio,
            L::XmlDepth
            | L::XmlNodeCount
            | L::XmlAttributesPerElement
            | L::XmlAttributeCount
            | L::XmlAttributeWork
            | L::XmlMarkupCharacters
            | L::TerminalsPerDefinition
            | L::DxfBlockExpansion
            | L::TableFiles
            | L::ArchiveEntryCount
            | L::SharedStringCount
            | L::RowCount
            | L::ColumnCount
            | L::CellCount
            | L::Parts
            | L::InputFileCount
            | L::CollectionFiles
            | L::SymbolGraphics
            | L::ReadGraphics
            | L::Symbols => LimitForm::Count,
        }
    }
}

/// The type of an argument: [`Datum`] (a number or text taken from the file) unless the declaration names another.
macro_rules! argty {
    () => {
        Datum
    };
    ($ty:ty) => {
        $ty
    };
}

/// Declares the message kinds of the importers: per enum one variant for each kind, with its kind name after `=` and
/// the names of its arguments in braces (each an [`Arg`], or a word of the program by `name: Type`); the enum converts
/// into [`Say`], and `KINDS` lists every kind with the names of its arguments.
macro_rules! says {
    ($(
        $(#[$enum_meta:meta])*
        pub enum $name:ident {
            $( $(#[$meta:meta])* $variant:ident $({ $($arg:ident $(: $ty:ty)?),+ $(,)? })? = $kind:literal, )+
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
                        $arg: argty!($($ty)?)
                    ),+ })?
                ),+
            }

            impl From<$name> for Say {
                fn from(say: $name) -> Say {
                    match say {
                        $( $name::$variant $({ $($arg),+ })? => Say {
                            kind: $kind,
                            args: vec![ $($((stringify!($arg), <argty!($($ty)?) as ArgType>::arg($arg))),+)? ],
                        } ),+
                    }
                }
            }

            // A word of the program is the value of the argument its type names.
            $( $( $( $(
                const _: () = assert!(
                    <$ty as ArgType>::NAME.is_empty() || same(stringify!($arg), <$ty as ArgType>::NAME),
                    "an argument that is a word of the program is named by its type"
                );
            )? )+ )? )+
        )+

        /// Every kind with the names of its arguments.
        const KINDS: &[(&str, &[(&str, ArgClass)])] = &[ $($( ($kind, &[ $($((stringify!($arg), <argty!($($ty)?) as ArgType>::CLASS)),+)? ]), )+)+ ];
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
        CellNotIdent { column, value, ident_why: IdentWhy } = "tables-cell-not-ident",
        /// A cell is no unsigned integer.
        CellNotUint { column, value } = "tables-cell-not-uint",
        /// A number is out of range.
        CellOutOfRange { column, value } = "tables-cell-out-of-range",
        /// A cell is no integer.
        CellNotInt { column, value } = "tables-cell-not-int",
        /// A cell is no decimal (`number_why` says what is wrong with it).
        CellNotDec { column, value, number_why: NumberWhy } = "tables-cell-not-dec",
        /// A cross-section cell names an AWG gauge that is none (`AWG 50`).
        CellNotGauge { column, value } = "tables-cell-not-gauge",
        /// A cell is neither `true` nor `false`.
        CellNotBool { column, value } = "tables-cell-not-bool",
        /// A cell is no calendar date `YYYY-MM-DD`.
        CellNotDate { column, value } = "tables-cell-not-date",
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
        /// The unit of a technical value is not a unit of the format.
        CellTechUnitUnknown { column, symbol } = "tables-cell-tech-unit-unknown",
        /// A key of a keyed cell is repeated.
        CellKeyRepeated { column } = "tables-cell-key-repeated",
        /// A colour cell does not read (`colour_why` says why).
        CellColourInvalid { column, value, colour_why: ColourWhy } = "tables-cell-colour-invalid",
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
        Unknown { what: Thing, value } = "tables-unknown",
        /// As [`TablesSay::Unknown`], in a column.
        UnknownIn { what: Thing, value, column } = "tables-unknown-in",
        /// A row's parent chain is a cycle (`rows` names the table's rows).
        ParentCycle { rows: TableRows } = "tables-parent-cycle",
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
        /// A device has no CP of that designation: `points` are the `count` names it has.
        DeviceNoCp { device, designation, count, points } = "tables-device-no-cp",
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
        TemplateOrigin { part, template, fndef, role: Role } = "tables-template-origin",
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
        InterruptionPointWrongArrow { direction: Direction, arrow: Arrow, symbol } = "tables-interruption-point-wrong-arrow",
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
        CellNotJson { column, reason: ReaderSaid } = "tables-cell-not-json",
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
        /// A rectangle cell's second corner is smaller than its first.
        RectReversed { value } = "tables-rect-reversed",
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
        ItemAttributeBad { name, value, why: DecimalWhy } = "qet-item-attribute-bad",
        /// A value is out of its range or does not read (`attribute` is the QET attribute, `why` as above).
        ItemValueBad { attribute, why: DecimalWhy } = "qet-item-value-bad",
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
        ItemUserPropertyBad { name, ident_why: IdentWhy } = "qet-item-user-property-bad",
        /// A text has too many lines.
        ItemTextLines = "qet-item-text-lines",
        /// A text line is out of range.
        ItemTextLineRange = "qet-item-text-line-range",
        /// A `text_from` is not understood.
        ItemTextFromBad { value } = "qet-item-text-from-bad",
        /// The composite identifier does not read (`reason` is the identifier rule's own text).
        ItemCompositeBad { ident_why: IdentWhy } = "qet-item-composite-bad",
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
        ShapeOutOfRange { why: DecimalWhy } = "qet-shape-out-of-range",
        /// A dash-dot-dot pen is drawn dash-dot.
        ShapeDashDotDot = "qet-shape-dash-dot-dot",
        /// A pen style is drawn solid.
        ShapePenStyle { value } = "qet-shape-pen-style",
        /// A pen colour is drawn black.
        ShapePenColour { value } = "qet-shape-pen-colour",
        /// A brush is drawn solid.
        ShapeBrush { value } = "qet-shape-brush",
        /// An image is skipped: the file is larger than the limit.
        ImageTooLarge { size: Bytes, limit: Bytes } = "qet-image-too-large",
        /// An image is skipped: the file is refused (`image_why` says why).
        ImageRefused { image_why: ImageWhy } = "qet-image-refused",
        /// An image is skipped: it has no size of its own.
        ImageNoSize = "qet-image-no-size",
        /// An image is skipped: bad position.
        ImageBadPosition = "qet-image-bad-position",
        /// An image is skipped: its corner is out of range.
        ImageOutOfRange { why: DecimalWhy } = "qet-image-out-of-range",
        /// An image's rotation is dropped.
        ImageRotationDropped = "qet-image-rotation-dropped",
        // The project file.
        /// A collection path is given twice.
        CollectionPathTwice = "qet-collection-path-twice",
        /// An element definition is refused (`reason` is the importer's own text).
        DefinitionRefused { reason: Say } = "qet-definition-refused",
        /// The symbol map binds elements to a function definition.
        SymbolMapBound { file, line, count, key } = "qet-symbol-map-bound",
        /// No element of the set uses the definition a symbol map row names.
        SymbolMapUnused { file, line } = "qet-symbol-map-unused",
        /// A per-folio title-block value differs between folios.
        PerFolioValueDiffers { property_set: PropertySet, name, distinct, list } = "qet-per-folio-value-differs",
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
        /// Terminals of a strip without a usable designation are numbered after its others.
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
        LogoNotImported { logo, logo_reason: LogoReason } = "qet-logo-not-imported",
        /// An element is dropped, with the reason (`drop_reason`: `builtin-fndef`, `cable-or-fndef`, `master-or-fndef`, `ip-fndef` or
        /// `terminal-builtin-fndef`).
        ElementDropped { drop_reason: DropReason } = "qet-element-dropped",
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
        ConductorDropped { which, end_reason: EndReason } = "qet-conductor-dropped",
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
        WireUnrouted { route_reason: RouteReason } = "qet-wire-unrouted",
        /// A conductor's stored path is not kept: QET's automatic path is used (`route_reason` as for
        /// [`QetSay::WireUnrouted`]).
        WireStoredPathNotKept { route_reason: RouteReason } = "qet-wire-stored-path-not-kept",
        /// A folder of an element collection is below the deepest folder read (`path` inside the collection).
        CollectionTooDeep { path, depth } = "qet-collection-too-deep",
        /// A file of an element collection is larger than an element definition may be.
        CollectionTooLarge { path, limit: Bytes } = "qet-collection-too-large",
        /// A file of an element collection is no UTF-8 text.
        CollectionNotUtf8 { path } = "qet-collection-not-utf8",
        /// A file of an element collection is not converted (`reason` is the reader's own text).
        CollectionNotConverted { path, reason: Say } = "qet-collection-not-converted",
        /// A file of an element collection holds the same element as an earlier file: kept once.
        CollectionElementTwice { path } = "qet-collection-element-twice",
    }

    /// What became of a part's pieces and pins where a part was laid over the one held (doc 14 §5.2.3): a line of What
    /// changes. A piece is named by its function and its pins.
    pub enum PartSay {
        /// A piece of the file comes in.
        PieceComesIn { piece: Named } = "part-piece-comes-in",
        /// A piece has other pins now.
        PieceHasPins { piece: Named, pins } = "part-piece-has-pins",
        /// A piece the part took from its file goes: the file no longer has it.
        PieceGoes { piece: Named } = "part-piece-goes",
        /// A pin goes with what was typed on it (`fields`, the words of the fields).
        TypedPinGoes { pin, fields: Named } = "part-typed-pin-goes",
        /// A pin comes in that no piece has.
        PinWaits { pin } = "part-pin-waits",
        /// The pins of an unnamed piece take their names from the file.
        PieceNamed { piece: Named, pins } = "part-piece-named",
        /// Pins take the file's description, which they lacked.
        PinsDescribed { pins } = "part-pins-described",
        /// A person's piece stays, which the file reads as another function.
        PieceReadAs { piece: Named, theirs: Named } = "part-piece-read-as",
        /// A person's piece stays, whose pins the file names otherwise.
        PieceReadPins { piece: Named, pins } = "part-piece-read-pins",
        /// A person's piece stays; the file does not say what the part is and names pins it has not.
        PieceNotKnown { piece: Named, pins } = "part-piece-not-known",
        /// The part stays of its kind, which its pieces need; the file reads it as another.
        KindStays { kind: Named, theirs: Named } = "part-kind-stays",
        /// A piece of the file is not taken: a piece that stays has pins of it.
        PieceNotTaken { theirs: Named, pins, piece: Named } = "part-piece-not-taken",
        /// A piece of the file stays out: a person took it out of the part.
        PieceStaysOut { theirs: Named } = "part-piece-stays-out",
        /// A pin of the file stays out: a person took it out of the part.
        PinStaysOut { pin } = "part-pin-stays-out",
        /// A piece stays as it is in the project: something is attached to a pin it would lose.
        PieceInUse { piece: Named, device: Named, what: Named, pin } = "part-piece-in-use",
        /// A pin of no piece stays in the project: something is attached to it.
        PinInUse { device: Named, what: Named, pin } = "part-pin-in-use",
        /// A document file of the source stays out: a person removed it from the part.
        DocumentStaysOut { file } = "part-document-stays-out",
        /// A document file that changed under its name replaces the one the part had.
        DocumentReplaced { file } = "part-document-replaced",
    }

    /// The findings of the EPLAN imports (EW-IMP-201 to 212): the Data Portal parts files (EDZ, part XML) and the
    /// report spreadsheets. A designation or a name is the source's own.
    pub enum EplanSay {
        /// The Data Portal terms notice was shown before an EDZ import (EW-IMP-201).
        TermsNoticeShown = "eplan-terms-notice-shown",
        /// A part's function definition is not in the function-definition table: its pins are generic.
        FnDefNotMapped { definition, part } = "eplan-fndef-not-mapped",
        /// A PLC part's channels are not read: it is a box with its pins, without channels and addresses (EW-IMP-202).
        PlcPartBox { part } = "eplan-plc-part-box",
        /// The pins of a part's piece are not those of its function, and its file does not say what each carries: the
        /// piece is a black box of them (EW-IMP-202).
        PinsNotKnown { part, pins } = "eplan-pins-not-known",
        /// A valve part has coils and pilot ports that no valve function of its way names alone: it keeps the
        /// function of its row, with its solenoids as far as the coils go.
        ValveCoilsKept { part, coils, pilots } = "eplan-valve-coils-kept",
        /// A part's pieces and ports are read from its schematic macro (`macro_file`, its file name): its part file
        /// holds no function template (EW-IMP-208).
        MacroRead { part, macro_file } = "eplan-macro-read",
        /// A part's pieces are read from its schematic macro's first variant, the macro having no fluid variant
        /// (EW-IMP-208).
        MacroReadNotFluid { part, macro_file } = "eplan-macro-read-not-fluid",
        /// A part names its schematic macro, which the file does not hold: it comes in without pieces (EW-IMP-209).
        MacroAbsent { part, macro_file } = "eplan-macro-absent",
        /// A part's schematic macro cannot be read (above a limit, no XML, of another PXF version or without a
        /// function): it comes in without pieces (EW-IMP-209).
        MacroUnreadable { part, macro_file } = "eplan-macro-unreadable",
        /// A sensor part comes in as its cylinder sensor mark, plugged only, its wires `pins` held until a person
        /// chooses its electrical piece (EW-IMP-210).
        SensorMarkOnly { part, pins } = "eplan-sensor-mark-only",
        /// A part read again keeps what a person made of it where its file says otherwise: `line` says what
        /// (EW-IMP-211).
        LeftAsMade { part, line: Say } = "eplan-left-as-made",
        /// The EDZ is a ZIP archive, not a 7-Zip archive.
        EdzIsZip = "eplan-edz-is-zip",
        /// 3D model files of an EDZ are ignored.
        EdzModelsIgnored { count } = "eplan-edz-models-ignored",
        /// Files of an EDZ without a file ending are not read.
        EdzMembersIgnored { count } = "eplan-edz-members-ignored",
        /// Other files of an EDZ are not read, counted by their endings (`list`: `4 .dwg, 2 .xml`).
        EdzNotRead { list } = "eplan-edz-not-read",
        /// How many parts a file chosen with others holds.
        FileHolds { file, count } = "eplan-file-holds",
        /// The document files an EDZ holds for a part (EW-IMP-212).
        PartDocuments { part, count } = "eplan-part-documents",
        /// A document file of an EDZ that none of its parts names is left out.
        DocumentUnnamed { file } = "eplan-document-unnamed",
        /// A document file is above the size its format may have and is left out (EW-IMP-212).
        DocumentTooLarge { file, size: Bytes, limit: Bytes } = "eplan-document-too-large",
        /// Document files do not come into a project's copy of a part (EW-IMP-212).
        DocumentsNotInProject { count } = "eplan-documents-not-in-project",
        /// Lengths in another unit are converted to nanometres.
        LengthUnitConverted { file_unit } = "eplan-length-unit-converted",
        /// A part has more pins than one part or one file may have.
        PartPinsLimit { part, skipped } = "eplan-part-pins-limit",
        /// A part's identifier (`ident`: `type-number` or `order-number`) is not valid and is left out.
        PartIdentNotValid { ident: PartIdent, value, part } = "eplan-part-ident-not-valid",
        /// A language of a part's description is not a language and a text.
        PartDescriptionLanguage { value, part } = "eplan-part-description-language",
        /// A part's length (`dimension`: `width`, `height` ...) is not a length and is left out.
        PartLengthBad { dimension: Dimension, value, part } = "eplan-part-length-bad",
        /// A tube's colour is no colour code of the program and is left out.
        TubeColour { value, part } = "eplan-tube-colour",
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
        ReportColumnMissing { header, report_member: ReportMember } = "eplan-report-column-missing",
        /// A column of the report table is not mapped.
        ReportColumnUnmapped { header } = "eplan-report-column-unmapped",
        /// A designation of a report row is no designation.
        NotDesignation { value } = "eplan-not-designation",
        /// A designation is listed twice.
        ListedTwice { value } = "eplan-listed-twice",
        /// A row names no strip and terminal.
        NotStripAndTerminal { value } = "eplan-not-strip-and-terminal",
        /// Designations of a report begin with a place, which is kept beside the tag.
        PlacesInProperties { count } = "eplan-places-in-properties",
        /// A terminal named PEN comes in as an ordinary one: there is no PEN terminal.
        PenTerminal { terminal } = "eplan-pen-terminal",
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
        /// Findings beyond the report's cap are counted, not listed.
        FindingsCapped { count, limit } = "eplan-findings-capped",
    }

    /// The findings of the parts import from a table (`ew-import-catalog`), which the EPLAN parts readers share.
    pub enum CatalogSay {
        /// A manufacturer cell was mapped to a record of the master list through its aliases.
        MakerAliased { maker, name, key } = "catalog-maker-aliased",
        /// A manufacturer the master list does not know was recorded as a new one.
        MakerNew { name, key } = "catalog-maker-new",
        /// A column the map names (as a member of the part) is not in the table.
        MapColumnMissing { header, member: PartMember } = "catalog-map-column-missing",
        /// A column of the table the map does not name.
        ColumnUnmapped { header } = "catalog-column-unmapped",
        /// Rows have values beyond the last header.
        RowsBeyondHeader { count } = "catalog-rows-beyond-header",
        /// A part number names several parts ("A / B"): imported as the candidates.
        PartNumberSplit { number, count, candidates } = "catalog-part-number-split",
        /// A row repeats an earlier row with the same content.
        RowRepeats { line } = "catalog-row-repeats",
        /// A filled cell of a row is not imported: the part of the row's kind has no such field.
        CellNoField { column, value, member: PartMember } = "catalog-cell-no-field",
        /// A filled cell of a row is not imported: another column of the row fills the same field and wins.
        CellSameField { column, value, member: PartMember, other } = "catalog-cell-same-field",
        /// A cable's filled tick Pre-assembled is not imported: the row sells the cable by the metre.
        CellTickByMetre { column, value, other } = "catalog-cell-tick-by-metre",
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
        /// The host refuses a row: its column holds a value it refuses.
        RejectFieldRefused { column } = "catalog-reject-field-refused",
        /// The host refuses a row: the part the Like column names is not known.
        RejectLikeUnknown { part } = "catalog-reject-like-unknown",
        /// The host refuses a row: several makers have the number the Like column names (`makers` joined by commas).
        RejectLikeSeveral { part, makers } = "catalog-reject-like-several",
        /// The host refuses a row: the part is not his to change.
        RejectNotHis { number } = "catalog-reject-not-his",
        /// The host refuses a row: it is the same as a part he can read.
        RejectSameAsReadable = "catalog-reject-same-as-readable",
        /// A part kind cell names no kind.
        RejectKindUnknown { column, kind } = "catalog-reject-kind-unknown",
        /// An order unit cell names no order unit.
        RejectUnitUnknown { column, order_unit } = "catalog-reject-unit-unknown",
        /// A GTIN cell is not 8, 12, 13 or 14 digits.
        RejectGtin { column, value } = "catalog-reject-gtin",
        /// A technical value has a unit the format does not know.
        RejectTechUnit { column, value, symbol } = "catalog-reject-tech-unit",
        /// A technical value cell does not read (`reason` is the reader's own text).
        RejectTechValue { column, value, reason: ReaderSaid } = "catalog-reject-tech-value",
        /// The number of a cell reads two ways (`1,500`): the two readings, with the cell's unit.
        RejectTwoReadings { column, value, thousands, decimal } = "catalog-reject-two-readings",
        /// The number of a technical value cell is no decimal of the format.
        RejectTechNumber { column, value, number_why: NumberWhy } = "catalog-reject-tech-number",
        /// A cell whose value the format stores as an identifier (a part number, a type designation, an order number,
        /// a technical value's word) is no identifier.
        RejectNotIdent { column, value, ident_why: IdentWhy } = "catalog-reject-not-ident",
        /// A part number is no identifier.
        RejectNumberNotIdent { number, ident_why: IdentWhy } = "catalog-reject-number-not-ident",
        /// The key a manufacturer is recorded by (its name in capitals, without spaces and punctuation) is no
        /// identifier.
        RejectMakerNotIdent { maker, ident_why: IdentWhy } = "catalog-reject-maker-not-ident",
        /// A manufacturer cannot be recorded (`reason` is the reader's own text).
        RejectMakerUnrecordable { maker, reason: ReaderSaid } = "catalog-reject-maker-unrecordable",
        /// A value of the row does not parse (`reason` is the reader's own text).
        RejectValueUnparsed { reason: ReaderSaid } = "catalog-reject-value-unparsed",
    }

    /// What the one reader of table files (`ew-import-catalog`) says of a file beside its rows, which each import of a
    /// table passes on.
    pub enum SheetSay {
        /// Rows stand above the row of column names, and none of them is read.
        RowsAbove { count } = "table-rows-above",
        /// A cell holds a spreadsheet's error, which is not read.
        ErrorCell { row, column, error } = "table-error-cell",
    }

    /// The findings of the DXF and DWG imports (EW-IMP-251 to 257) and of the symbol wizard.
    pub enum DxfSay {
        /// The drawing names no unit; it was read in the unit chosen (`unit` is the unit's short name, `mm`).
        UnitChosen { unit: LengthUnit } = "dxf-unit-chosen",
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

    /// What an importer or the host refuses a whole file for (an [`crate::ImportError`]): a limit, a file that is no
    /// well-formed document of its format, a drawing, a table or an archive that is not read. A reader's own text (a
    /// parser's, a library's) is an argument as it stands; the rest is the program's words.
    pub enum RefuseSay {
        /// The input exceeds a limit (`limit_what`, the limit).
        Limit { limit_what: LimitWhat, limit } = "refused-limit",
        /// A file's input exceeds a limit (a table, an entry of an archive: `file` names it).
        LimitOf { limit_what: LimitWhat, file, limit } = "refused-limit-of",
        /// A cell of a table is larger than a cell may be (the `line` of the table).
        LimitCell { line, limit: Bytes } = "refused-limit-cell",
        /// The bytes are no PDF that can be read (damaged or encrypted).
        PdfUnreadable = "refused-pdf-unreadable",
        /// The PDF has more pages than are read.
        PdfTooManyPages { pages, max } = "refused-pdf-too-many-pages",
        /// The page asked for is not in the PDF.
        PdfNoPage { page, pages } = "refused-pdf-no-page",
        /// An XML reader's own text.
        XmlReader { reason: ReaderSaid } = "refused-xml-reader",
        /// The file declares a DOCTYPE, which is refused.
        Doctype = "refused-doctype",
        /// The file is no UTF-8 text, from `byte` on.
        NotUtf8At { byte } = "refused-not-utf8-at",
        /// The file is no UTF-8 text.
        NotUtf8 = "refused-not-utf8",
        /// The XML reader's thread cannot be started.
        ParserThread { reason: ReaderSaid } = "refused-parser-thread",
        /// An XML entity is not known.
        UnknownEntity { entity } = "refused-unknown-entity",
        /// The name of a file is empty.
        InputNameEmpty = "refused-input-name-empty",
        /// The name of a file is a path.
        InputNameNotAFileName = "refused-input-name-path",
        /// The root of a QElectroTech definition is not a definition.
        QetRootNotDefinition { root } = "refused-qet-root-not-definition",
        /// The root of a QElectroTech file is not a project.
        QetRootNotProject { root } = "refused-qet-root-not-project",
        /// The function definition made for an element has connection points twice.
        QetFnDefDuplicateCps = "refused-qet-fndef-duplicate-cps",
        /// The symbol made for an element has connection points twice.
        QetSymbolDuplicateCps = "refused-qet-symbol-duplicate-cps",
        /// A row of the symbol map names other connection points than the element has terminals.
        QetMapCpsCount { line, name, terminals, count } = "refused-qet-map-cps-count",
        /// A row of the symbol map names no connection points, and the function definition has fewer than the element has
        /// terminals.
        QetMapCpsFewer { line, name, terminals, key, count } = "refused-qet-map-cps-fewer",
        /// A row of the symbol map gives the symbol connection points twice.
        QetMapCpsDuplicate { line } = "refused-qet-map-cps-duplicate",
        /// An archive uses encryption or a compression method that is not read.
        EplanArchiveMethod = "refused-eplan-archive-method",
        /// An archive names a member by a path it must not use.
        EplanArchiveEntryName { name_why: ArchiveNameWhy, name } = "refused-eplan-archive-entry-name",
        /// An archive names a member twice.
        EplanArchiveEntryTwice { name } = "refused-eplan-archive-entry-twice",
        /// A part file is no XML text.
        EplanBinaryPart = "refused-eplan-binary-part",
        /// An archive is damaged.
        EplanArchiveDamaged = "refused-eplan-archive-damaged",
        /// The EDZ holds no part data.
        EplanNoPartData = "refused-eplan-no-part-data",
        /// The length unit of a part file is not known.
        EplanUnknownUnit { unit } = "refused-eplan-unknown-unit",
        /// A part inside a part (the `line`).
        EplanNestedPart { line } = "refused-eplan-nested-part",
        /// A member of the EDZ holds no part.
        EplanMemberNoPart { member } = "refused-eplan-member-no-part",
        /// The file holds no part.
        EplanFileNoPart = "refused-eplan-file-no-part",
        /// A column of the map is not in the table.
        MapColumnMissing { header, member: PartMember } = "refused-map-column-missing",
        /// A column of an EPLAN report's map is not in the table.
        ReportColumnMissing { header, report_member: ReportMember } = "refused-report-column-missing",
        /// A function definition the map names is missing.
        EplanFnDefMissing { key } = "refused-eplan-fndef-missing",
        /// The key of a map is no name.
        MapKeyNotName = "refused-map-key-not-name",
        /// A workbook has no sheet.
        WorkbookNoSheet = "refused-workbook-no-sheet",
        /// A table has no header row.
        NoHeaderRow = "refused-no-header-row",
        /// The drawing names no unit and none was chosen.
        DxfNoUnit = "refused-dxf-no-unit",
        /// The drawing has no layout of this name.
        DxfNoLayout { name } = "refused-dxf-no-layout",
        /// The file has no DXF section.
        DxfNoSection = "refused-dxf-no-section",
        /// A coordinate of an outline is outside the range of a part.
        DxfOutlineRange = "refused-dxf-outline-range",
        /// A group code is no number.
        DxfGroupCodeNotNumber = "refused-dxf-group-code-not-number",
        /// The file ends after a group code.
        DxfEndsAfterGroupCode = "refused-dxf-ends-after-group-code",
        /// A group code is not known.
        DxfUnknownGroupCode { code } = "refused-dxf-unknown-group-code",
        /// The value of a group code is no number.
        DxfValueNotNumber { code } = "refused-dxf-value-not-number",
        /// The value of a group code is no integer.
        DxfValueNotInteger { code } = "refused-dxf-value-not-integer",
        /// The binary file ends inside a value.
        DxfBinaryEndsInValue = "refused-dxf-binary-ends-in-value",
        /// The binary file ends inside a string.
        DxfBinaryEndsInString = "refused-dxf-binary-ends-in-string",
        /// No DWG converter is configured.
        DwgNoConverter = "refused-dwg-no-converter",
        /// The DWG converter failed (`why` is the system's own text: an error of the folder or the files, the converter's
        /// exit status).
        DwgFailed { why: ReaderSaid } = "refused-dwg-failed",
        /// The DWG converter ended with an exit code that is not success.
        DwgExited { code } = "refused-dwg-exited",
        /// The DWG converter ran longer than it may.
        DwgTimedOut { seconds } = "refused-dwg-timed-out",
        /// The DWG converter wrote no DXF.
        DwgNoOutput = "refused-dwg-no-output",
        /// No working folder could be made for the DWG conversion.
        DwgNoWorkFolder = "refused-dwg-no-work-folder",
        /// The DXF the DWG converter wrote is larger than an import reads.
        DwgOutputTooLarge { limit: Bytes } = "refused-dwg-output-too-large",
        /// The DWG conversion was cancelled.
        DwgCancelled = "refused-dwg-cancelled",
        /// The importer stopped on an internal error.
        ImporterPanicked { file } = "refused-importer-panicked",
        /// The batch an importer made breaks the importer contract.
        ImportContract { file, breach: Breach } = "refused-import-contract",
        /// The tables are imported into the fixed lineage only.
        TablesLineageOnly = "refused-tables-lineage-only",
        /// A table file is given twice.
        TablesFileTwice { file } = "refused-tables-file-twice",
        /// The project table has no project row.
        TablesNoProject = "refused-tables-no-project",
        /// The project the import targets is not the project the table names.
        TablesProjectMismatch { context, key, project } = "refused-tables-project-mismatch",
        /// The project row is unusable.
        TablesProjectUnusable = "refused-tables-project-unusable",
        /// A table has an empty header row.
        HeaderRowEmpty = "refused-header-row-empty",
        /// A table is no UTF-8 text.
        TableNotUtf8 = "refused-table-not-utf8",
        /// A quoted field is not closed.
        QuoteNotClosed = "refused-quote-not-closed",
        /// Text follows the closing quote of a field.
        TextAfterQuote { text } = "refused-text-after-quote",
        /// A column of a table appears twice.
        ColumnTwice { header } = "refused-column-twice",
        /// A member of the map is read only where the part's fields are known.
        MapMemberNeedsFields { member: PartMember } = "refused-map-member-needs-fields",
        /// A name for a saved column map is no source key.
        SourceKeyBad { key } = "refused-source-key-bad",
        /// A column map file cannot be read.
        MapSyntax { reason: ReaderSaid } = "refused-map-syntax",
        /// A column map names a member that is no part member.
        MapUnknownMember { member } = "refused-map-unknown-member",
        /// A column map names a field of a part that is not typed into its sheet as one value.
        MapReadOnlyMember { member: PartMember } = "refused-map-read-only-member",
        /// A technical-data or free-property key of a column map is not an identifier.
        MapBadKey { member } = "refused-map-bad-key",
        /// A description language of a column map is not a canonical language tag.
        MapBadLanguage { language } = "refused-map-bad-language",
        /// A column map has no column for a member a part needs.
        MapMissing { member: PartMember } = "refused-map-missing",
        /// A member of a column map has an empty column header.
        MapEmptyHeader { member: PartMember } = "refused-map-empty-header",
        /// A column map names the description both neutral and per language.
        MapMixedDescription = "refused-map-mixed-description",
        /// The workbook has no sheet of this name.
        WorkbookNoSheetNamed { name } = "refused-workbook-no-sheet-named",
        /// A ZIP archive has no central directory.
        ZipNoCentralDirectory = "refused-zip-no-central-directory",
        /// A ZIP archive's central directory is broken.
        ZipBrokenCentralDirectory = "refused-zip-broken-central-directory",
        /// A ZIP64 workbook is not read.
        Zip64 = "refused-zip64",
        /// An encrypted workbook is not read.
        ZipEncrypted = "refused-zip-encrypted",
        /// The name of an entry of an archive is refused (`reason` is the rule's own text).
        ZipEntryName { name_why: ArchiveNameWhy, name } = "refused-zip-entry-name",
        /// An entry of an archive is listed twice.
        ZipEntryTwice { name } = "refused-zip-entry-twice",
        /// An entry of an archive is broken.
        ZipEntryBroken { name } = "refused-zip-entry-broken",
        /// An entry of an archive cannot be inflated.
        ZipEntryInflate { name } = "refused-zip-entry-inflate",
        /// An entry uses a compression method that is not read.
        ZipCompression { method, name } = "refused-zip-compression",
        /// An entry unpacks to another size than its directory states.
        ZipEntrySize { name, actual, stated } = "refused-zip-entry-size",
        /// An entry of an archive is no UTF-8 text.
        ZipEntryNotUtf8 { name } = "refused-zip-entry-not-utf8",
        /// A part of a workbook declares a DOCTYPE.
        XlsxDoctype = "refused-xlsx-doctype",
        /// A target of a relationship leaves the archive.
        XlsxTargetLeaves { target } = "refused-xlsx-target-leaves",
        /// A shared-string index is no number.
        XlsxSharedIndex { value } = "refused-xlsx-shared-index",
        /// A shared string does not exist.
        XlsxSharedMissing { index } = "refused-xlsx-shared-missing",
        /// The workbook part is missing.
        XlsxNoWorkbookPart { part } = "refused-xlsx-no-workbook-part",
        /// A sheet relationship is missing.
        XlsxSheetRelationship { rid } = "refused-xlsx-sheet-relationship",
        /// The part of a sheet is missing.
        XlsxNoSheetPart { path } = "refused-xlsx-no-sheet-part",
        /// A row number is no number.
        XlsxRowNumber { value } = "refused-xlsx-row-number",
        /// A cell reference does not read.
        XlsxCellReference { value } = "refused-xlsx-cell-reference",
        /// The root of an AutomationML file is not `CAEXFile`.
        CaexRoot { root } = "refused-caex-root",
        /// The CAEX version is not read.
        CaexVersion { version } = "refused-caex-version",
        /// The file holds no AutomationML project.
        CaexNoProject = "refused-caex-no-project",
        /// An attribute of an AutomationML element is no whole number.
        CaexAttributeNotNumber { name, element, value } = "refused-caex-attribute-not-number",
        /// The file ends inside an element.
        FileEndsInElement = "refused-file-ends-in-element",
        /// The file holds no element.
        FileNoElement = "refused-file-no-element",
        /// The file holds more than one root element.
        FileManyRoots = "refused-file-many-roots",
    }
}

/// A file name that is no file name, as a refusal says it.
impl From<crate::InputNameError> for Say {
    fn from(e: crate::InputNameError) -> Say {
        match e {
            crate::InputNameError::Empty => RefuseSay::InputNameEmpty.into(),
            crate::InputNameError::NotAFileName => RefuseSay::InputNameNotAFileName.into(),
        }
    }
}

/// What is wrong with a decimal, by the error that says it; an error a decimal cannot meet is no reason of its own.
impl From<&ew_units::UnitsError> for NumberWhy {
    fn from(e: &ew_units::UnitsError) -> NumberWhy {
        use ew_units::UnitsError as U;
        match e {
            U::InvalidDecimal => NumberWhy::Malformed,
            U::NonCanonicalDecimal => NumberWhy::NotCanonical,
            U::DecimalOverflow => NumberWhy::OutOfRange,
            _ => NumberWhy::Other,
        }
    }
}

/// Why a text is no identifier, as a word of the program.
impl From<&ew_mltext::TextError> for IdentWhy {
    fn from(e: &ew_mltext::TextError) -> IdentWhy {
        use ew_mltext::TextError as T;
        match e {
            T::NotNfc => IdentWhy::NotNfc,
            T::EmptyIdent => IdentWhy::Empty,
            T::SurroundingWhitespace => IdentWhy::SurroundingWhitespace,
            T::ControlCharacter => IdentWhy::ControlCharacter,
            _ => IdentWhy::Other,
        }
    }
}
