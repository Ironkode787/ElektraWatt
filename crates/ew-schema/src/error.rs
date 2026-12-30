// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The error type of the value encodings and the record envelope.

use std::cell::Cell;
use std::fmt;

/// A violation of the canonical encoding (doc 05 §3.1–§3.2) found while reading or building a value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SchemaError {
    /// A number with a fraction or an exponent (EW-CORE-007: there are no floats anywhere).
    Float,
    /// An integer outside ±(2⁵³ − 1).
    IntegerOutOfRange,
    /// A rectangle whose second corner is smaller than its first on some axis.
    ReversedRect,
    /// A date that is not a valid `YYYY-MM-DD` calendar date.
    InvalidDate,
    /// A hash that is not `sha256:` followed by 64 lower-case hexadecimal digits.
    InvalidHash,
    /// A colour specification without codes or with more than two codes.
    ColourCount,
    /// A record or library document without a string `$k` member.
    MissingKind,
    /// A `$k` that names no implemented kind where one is required.
    UnknownKind(String),
    /// A `$k` of the wrong family: a library kind in a JSON Lines record or a record kind in a library
    /// document.
    WrongFamily(String),
    /// A `$v` this reader cannot read: migrations run before typed deserialisation (ADR-0011 decision 3).
    UnsupportedVersion {
        /// The `$k` of the record.
        kind: &'static str,
        /// The version in the file.
        found: u16,
        /// The version this reader implements.
        expected: u16,
    },
    /// Text that is not one JSON value (EW-CORE-005).
    Json {
        /// The parser's message, with line and column.
        message: String,
    },
    /// A member name repeated within one object (doc 05 §3.6).
    DuplicateMember {
        /// The JSON Pointer of the object.
        path: String,
        /// The repeated name.
        key: String,
    },
    /// A set or keyed list out of order (doc 05 §3.2: sets sorted by element JSON, keyed lists by key).
    UnsortedList {
        /// The JSON Pointer of the first element out of order.
        path: String,
    },
    /// A set element or a keyed-list key that occurs twice.
    DuplicateKey {
        /// The JSON Pointer of the second occurrence.
        path: String,
        /// The element's JSON text or the key.
        key: String,
    },
    /// A slot listed twice in a symbol's arrangement (FR-SYM-012): the slots are a set, read in any order.
    SlotListedTwice {
        /// The JSON Pointer of the second occurrence.
        path: String,
        /// The arrangement's name.
        arrangement: String,
        /// The slot.
        slot: u16,
    },
    /// A value whose tag names a known variant but whose payload does not parse (EW-CORE-017,
    /// ADR-0011 amendment 2). Strict readers fail with it; `Record::load` keeps the value as `Unknown`.
    MalformedVariant(MalformedVariant),
    /// Any other violation at a path (EW-CORE-007): a wrong type, a missing member, a bad value.
    Invalid {
        /// The JSON Pointer of the value.
        path: String,
        /// What is wrong.
        message: String,
    },
    /// A company colour code that is one of the IEC 60757 codes, which would re-read as that code.
    CompanyCodeIsIec(String),
    /// A value that a type of this workspace refuses inside its own `Deserialize` (a text that is not NFC, an integer
    /// outside the JSON-safe range): the typed error of that type, where serde passed on its message alone.
    Cause {
        /// The JSON Pointer of the value.
        path: String,
        /// The type's own error.
        cause: Cause,
    },
}

/// The error of a type of the workspace that refuses a value inside its own `Deserialize`: the type that
/// [`refused_cause`](crate::refused_cause) recovers where serde's `custom` takes the message alone
/// ([`SchemaError::Cause`]). Every such type keeps its error for the one reader that asks, as it refuses (`take_refused`
/// of `ew-mltext`, `ew-units`, `ew-ids` and `ew-rds`, and this crate's own for [`ValueCause`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cause {
    /// A text, an identifier or a language tag (`MlText`, `Ident`, `LangTag`).
    Text(ew_mltext::TextError),
    /// A number, a decimal, a grid step or a quaternion (`Nm`, `Dec3`, `Grid`, `Quat9`).
    Units(ew_units::UnitsError),
    /// An ID (`Id`).
    Id(ew_ids::ParseIdError),
    /// An aspect of a designation (`Aspect`).
    Aspect(ew_rds::UnknownAspect),
    /// A letter code (`LetterCode`).
    Rds(ew_rds::RdsError),
    /// A value type of this crate (`Date`, `Sha256`, `ColourSpec`, `Bounds`, `Rgb`, `Digest128`, `Conflict`).
    Value(ValueCause),
    /// A structured error of this crate's own readers (a set out of order, a malformed variant, a number beyond the
    /// format's) that a read without a place passed on as its message alone.
    Schema(Box<SchemaError>),
}

/// Why a value type of this crate refuses its own encoded form (what [`Cause::Value`] holds).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ValueCause {
    /// A date that is no `YYYY-MM-DD` calendar date.
    Date,
    /// A hash that is no `sha256:` and 64 lower-case hexadecimal digits.
    Hash,
    /// A colour specification with no code or more than two.
    ColourCount,
    /// A rectangle whose second corner is smaller than its first.
    ReversedRect,
    /// A colour that is no `#rrggbb` in lower case, with the text as it was written.
    Rgb(String),
    /// A digest that is no 32 lower-case hexadecimal digits, with the text as it was written.
    Digest(String),
    /// A conflict record of no shape a conflict has.
    ConflictShape,
    /// A structure node of the product aspect, which is the device tree and never a node (doc 03 §5).
    ProductAspect,
    /// A value of a closed or open choice that is neither the choice's name nor an object of one member.
    NotAVariant,
    /// A PLC map that is neither an expression nor a list.
    NotAMap,
    /// A pin map that is neither a pattern nor a list of pin designations.
    NotAPinMap,
    /// A library document that is no object.
    NotADocument,
    /// A part document that has neither `file` nor `url`, or has both.
    DocumentSource,
    /// A part document web address that does not start with `http://` or `https://` and name a host, or holds white
    /// space, a control character or a backslash.
    WebAddress,
    /// A part document web address with a user name or password before its host.
    WebAddressUser,
}

thread_local! {
    static REFUSED: Cell<Option<ValueCause>> = const { Cell::new(None) };
}

impl ValueCause {
    /// This error as the error of the deserialiser `E`, which a value type of this crate refuses with. Serde's `custom`
    /// takes the message alone, so the error itself is kept for the one reader that asks ([`crate::refused_cause`]).
    pub(crate) fn refuse<E: serde::de::Error>(self) -> E {
        REFUSED.set(Some(self.clone()));
        E::custom(self)
    }

    /// A read of a value type of this crate begins: an error an earlier read left is not this read's.
    pub(crate) fn begin_read() {
        REFUSED.set(None);
    }

    /// The error a value type of this crate last refused with on this thread, once.
    pub(crate) fn take_refused() -> Option<ValueCause> {
        REFUSED.take()
    }
}

impl fmt::Display for ValueCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueCause::Date => f.write_str("not a valid YYYY-MM-DD date"),
            ValueCause::Hash => f.write_str("not a hash of the form sha256:<64 lower-case hex digits>"),
            ValueCause::ColourCount => f.write_str("a colour specification has one or two codes"),
            ValueCause::ReversedRect => {
                f.write_str("rectangle corners reversed: the minimum corner comes first")
            }
            ValueCause::Rgb(s) => write!(f, "not a colour \"#rrggbb\" in lower case: \"{s}\""),
            ValueCause::Digest(s) => write!(
                f,
                "`{s}` is not a 128-bit digest (32 lower-case hexadecimal digits)"
            ),
            ValueCause::ConflictShape => f.write_str(
                "a conflict record holds `base` (an object), `ours` and `theirs` (objects or \"deleted\"), or \
                 `kind` \"file\" with `path`, `side` and `lines`",
            ),
            ValueCause::ProductAspect => {
                f.write_str("the product aspect is the device tree and never a structure node (doc 03 §5)")
            }
            ValueCause::NotAVariant => f.write_str("expected a variant name or a one-member object"),
            ValueCause::NotAMap => f.write_str("expected a map expression or a list"),
            ValueCause::NotAPinMap => f.write_str("expected a pin pattern or a list of pin designations"),
            ValueCause::NotADocument => f.write_str("a library document is an object"),
            ValueCause::DocumentSource => {
                f.write_str("a document needs either a file or a web address, not both")
            }
            ValueCause::WebAddress => f.write_str("a web address starts with http:// or https://"),
            ValueCause::WebAddressUser => {
                f.write_str("a web address here has no user name or password in it")
            }
        }
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Text(e) => e.fmt(f),
            Cause::Units(e) => e.fmt(f),
            Cause::Id(e) => e.fmt(f),
            Cause::Aspect(e) => e.fmt(f),
            Cause::Rds(e) => e.fmt(f),
            Cause::Value(e) => e.fmt(f),
            Cause::Schema(e) => e.fmt(f),
        }
    }
}

impl From<ew_mltext::TextError> for Cause {
    fn from(e: ew_mltext::TextError) -> Cause {
        Cause::Text(e)
    }
}

impl From<ew_units::UnitsError> for Cause {
    fn from(e: ew_units::UnitsError) -> Cause {
        Cause::Units(e)
    }
}

impl From<ew_ids::ParseIdError> for Cause {
    fn from(e: ew_ids::ParseIdError) -> Cause {
        Cause::Id(e)
    }
}

/// A value whose tag names a variant this reader knows but whose payload does not parse (doc 05 §6.3,
/// EW-CORE-017). Within a major a known variant's payload never changes, so such a value is damage rather
/// than data of a newer format. `Record::load` keeps it verbatim as `Unknown` and returns it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MalformedVariant {
    /// The JSON Pointer of the enum value, relative to the record or document.
    pub path: String,
    /// The variant name the tag names.
    pub variant: String,
    /// Why the payload does not parse.
    pub message: String,
    /// The type's own error where the payload is refused by a type of this workspace ([`SchemaError::Cause`]), which
    /// `message` repeats in English.
    pub cause: Option<Cause>,
}

impl SchemaError {
    /// The JSON Pointer the error refers to, for the errors that carry one.
    pub fn path(&self) -> Option<&str> {
        match self {
            SchemaError::DuplicateMember { path, .. }
            | SchemaError::UnsortedList { path }
            | SchemaError::DuplicateKey { path, .. }
            | SchemaError::SlotListedTwice { path, .. }
            | SchemaError::Cause { path, .. }
            | SchemaError::Invalid { path, .. }
            | SchemaError::MalformedVariant(MalformedVariant { path, .. }) => Some(path),
            _ => None,
        }
    }
}

impl fmt::Display for MalformedVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "malformed value of the known variant \"{}\" at \"{}\": {}",
            self.variant, self.path, self.message
        )
    }
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::Float => f.write_str("floats are not allowed (EW-CORE-007)"),
            SchemaError::IntegerOutOfRange => f.write_str("integer outside ±(2^53 - 1)"),
            SchemaError::ReversedRect => {
                f.write_str("rectangle corners reversed: the minimum corner comes first")
            }
            SchemaError::InvalidDate => f.write_str("not a valid YYYY-MM-DD date"),
            SchemaError::InvalidHash => {
                f.write_str("not a hash of the form sha256:<64 lower-case hex digits>")
            }
            SchemaError::ColourCount => f.write_str("a colour specification has one or two codes"),
            SchemaError::MissingKind => f.write_str("missing string member \"$k\""),
            SchemaError::UnknownKind(k) => write!(f, "unknown kind \"{k}\""),
            SchemaError::WrongFamily(k) => write!(f, "kind \"{k}\" does not belong here"),
            SchemaError::UnsupportedVersion {
                kind,
                found,
                expected,
            } => write!(
                f,
                "kind \"{kind}\" has $v {found}, this reader implements $v {expected}; migrate first"
            ),
            SchemaError::Json { message } => write!(f, "not valid JSON: {message}"),
            SchemaError::DuplicateMember { path, key } => {
                write!(f, "duplicate member \"{key}\" in the object at \"{path}\"")
            }
            SchemaError::UnsortedList { path } => write!(
                f,
                "element at \"{path}\" is out of order (sets and keyed lists are sorted)"
            ),
            SchemaError::DuplicateKey { path, key } => {
                write!(f, "duplicate set element or key {key} at \"{path}\"")
            }
            // The arrangement and the slot name the place; the pointer is in `path`.
            SchemaError::SlotListedTwice {
                arrangement, slot, ..
            } => write!(f, "text arrangement \"{arrangement}\" lists slot {slot} twice"),
            SchemaError::MalformedVariant(m) => m.fmt(f),
            SchemaError::Invalid { path, message } => write!(f, "{message} at \"{path}\""),
            SchemaError::Cause { path, cause } => write!(f, "{cause} at \"{path}\""),
            SchemaError::CompanyCodeIsIec(code) => {
                write!(f, "company colour code \"{code}\" is an IEC 60757 code")
            }
        }
    }
}

impl std::error::Error for SchemaError {}
