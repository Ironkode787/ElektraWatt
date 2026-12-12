// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The error of running, normalising, validating, committing, undoing and redoing a command.

use std::fmt;

use ew_model::{AnyKey, ModelError};

use crate::meta::{Exposure, Origin};
use ew_l10n::Text;

/// Why a command was not committed. A failed command leaves the session unchanged.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CmdError {
    /// No command of this name (or alias) is registered.
    UnknownCommand {
        /// The name that was asked for.
        name: String,
    },
    /// The parameters do not satisfy the command's JSON Schema, or do not deserialise into its parameter
    /// struct.
    InvalidParams {
        /// The command's canonical name.
        command: String,
        /// The JSON Pointer of the offending value (`""` for the whole parameter object).
        path: String,
        /// What is wrong, by key: the window renders it in its language, the command line in English; boxed, so
        /// that the error stays small.
        text: Box<Text>,
    },
    /// A record the command names does not exist.
    NotFound {
        /// The missing key.
        key: AnyKey,
    },
    /// The command refused the edit (a domain rule of the command itself), with the reason and remedy.
    Rejected {
        /// The command's canonical name, or the normaliser's ID.
        source: String,
        /// Cause and remedy, by key: the window renders it in its language, the command line in English.
        text: Box<Text>,
        /// The part's missing datum the refusal comes from, where it comes from one: the window offers Edit part… for
        /// it (doc 07 §5.7).
        lack: Option<ew_derive::part_fields::PartLack>,
    },
    /// The origin may not submit a command of this exposure class (doc 17 §2.3, FR-EXT-030).
    Exposure {
        /// The command's canonical name.
        command: String,
        /// Its exposure class.
        exposure: Exposure,
        /// The refused origin.
        origin: Origin,
    },
    /// A `Cost::Bulk` command was submitted through `execute`; it runs as `preview` then `commit`
    /// (ADR-0008: bulk commands always preview).
    NeedsPreview {
        /// The command's canonical name.
        command: String,
    },
    /// A prevent rule of the plugged-in hook rejected the batch (ADR-0009 decision 3, strict mode): the rule
    /// ID such as `EW-TERM-002` and the finding's message, with a proposed alternative where the rule gives
    /// one.
    Prevented {
        /// The rule ID.
        rule: String,
        /// The records involved.
        keys: Vec<AnyKey>,
        /// The finding by key, a rule message of the check catalogue or a text of the commands' own (EW-REL-004): the
        /// window renders it in its language, the command line in English.
        text: Box<Text>,
    },
    /// The candidate snapshot was rejected by `Model::apply_with`: a structural invariant, a forbid link, the
    /// delete-time rule EW-INV-021 (a library copy that a `LibRef` names), a prevent rule or a stale op. Beside it the
    /// error by key, its records in words, which the window renders in its language; `None` for an
    /// error only a defect reaches (a revision that does not increase, a malformed op), which stays English.
    Model(ModelError, Option<Box<Text>>),
    /// Undo or redo cannot apply: there is no step, a checkpoint blocks it, or the model changed under it.
    History {
        /// What is wrong, in English.
        reason: String,
        /// Which of the four it is, which the window words in its language.
        block: HistoryBlock,
    },
    /// A bug: normalisers did not converge within three passes, or an internal step failed.
    Internal {
        /// What went wrong.
        reason: String,
    },
}

/// Why undo or redo cannot apply ([`CmdError::History`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HistoryBlock {
    /// A non-undoable checkpoint, the command `label`, stands before the step.
    Checkpoint {
        /// The checkpoint's command name.
        label: String,
    },
    /// There is no step to undo.
    NothingToUndo,
    /// There is no step to redo.
    NothingToRedo,
    /// The model changed under the step of the command `label`.
    Changed {
        /// The step's command name.
        label: String,
    },
}

impl CmdError {
    /// A refusal by a command or normaliser: its English text is `text`'s.
    pub fn rejected(source: impl Into<String>, text: Text) -> CmdError {
        CmdError::Rejected {
            source: source.into(),
            text: Box::new(text),
            lack: None,
        }
    }

    /// A refusal by a command for a part's missing datum `lack`: its English text is `text`'s.
    pub fn lacking(
        source: impl Into<String>,
        text: Text,
        lack: ew_derive::part_fields::PartLack,
    ) -> CmdError {
        CmdError::Rejected {
            source: source.into(),
            text: Box::new(text),
            lack: Some(lack),
        }
    }

    /// The part's missing datum a refusal comes from, where it comes from one.
    pub fn part_lack(&self) -> Option<ew_derive::part_fields::PartLack> {
        match self {
            CmdError::Rejected { lack, .. } => *lack,
            _ => None,
        }
    }

    /// An internal error.
    pub fn internal(reason: impl Into<String>) -> CmdError {
        CmdError::Internal {
            reason: reason.into(),
        }
    }

    /// Invalid parameters of `command` at the JSON Pointer `path`: its English text is `text`'s.
    pub fn invalid_params(command: impl Into<String>, path: impl Into<String>, text: Text) -> CmdError {
        CmdError::InvalidParams {
            command: command.into(),
            path: path.into(),
            text: Box::new(text),
        }
    }
}

impl From<ModelError> for CmdError {
    fn from(e: ModelError) -> CmdError {
        match e {
            ModelError::NotFound { key } => CmdError::NotFound { key },
            ModelError::Prevented { rule, keys, text } => CmdError::Prevented { rule, keys, text },
            // Without the model at hand, a record by its kind.
            other => {
                let text = model_error_text(&other, &|(kind, _)| crate::words::kind_words(kind));
                CmdError::Model(other, text.map(Box::new))
            }
        }
    }
}

impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CmdError::UnknownCommand { name } => write!(f, "unknown command `{name}`"),
            CmdError::InvalidParams { command, path, text } => {
                write!(f, "{command}: invalid parameters at `{path}`: {}", text.english())
            }
            CmdError::NotFound { key } => write!(f, "no record {}:{}", key.0, key.1),
            CmdError::Rejected { source, text, .. } => write!(f, "{source}: {}", text.english()),
            CmdError::Exposure {
                command,
                exposure,
                origin,
            } => write!(
                f,
                "{command}: exposure {exposure:?} is refused for origin {}",
                origin.label()
            ),
            CmdError::NeedsPreview { command } => {
                write!(f, "{command} is a bulk command: run it with preview and commit")
            }
            // A rule's pattern names its arguments: the check catalogue renders it.
            CmdError::Prevented { rule, text, .. } => {
                write!(f, "{rule}: {}", ew_checks::messages::text(text, "en-GB"))
            }
            CmdError::Model(e, _) => write!(f, "{e}"),
            CmdError::History { reason, .. } => write!(f, "history: {reason}"),
            CmdError::Internal { reason } => write!(f, "internal error: {reason}"),
        }
    }
}

impl std::error::Error for CmdError {}

/// A model error by key, its records named by `name`: a record a forbid link still names, a stale
/// step, a duplicate, an invariant by its code; `None` for an error only a defect reaches, and for a prevent rule or a
/// missing record, which [`CmdError`] carries as their own errors.
pub(crate) fn model_error_text(e: &ModelError, name: &dyn Fn(AnyKey) -> ew_l10n::TextArg) -> Option<Text> {
    Some(match e {
        ModelError::Referenced { target, referrer, .. } => {
            text!("refusal-model-referenced", name(*target), name(*referrer))
        }
        ModelError::StaleBefore { .. } => text!("refusal-model-stale"),
        ModelError::DuplicateRecord { key } => text!("refusal-model-duplicate", name(*key)),
        ModelError::DuplicateUnknownRecord { kind, .. } => text!("refusal-model-duplicate-unknown", kind),
        // The rule in words; its code stays in the error as it prints.
        ModelError::Invariant { id, keys, .. } => {
            let statement = invariant_text(id)?;
            match keys.first() {
                Some(k) => text!("refusal-model-invariant", statement, name(*k)),
                None => text!("refusal-model-invariant-bare", statement),
            }
        }
        ModelError::RevNotIncreasing { .. }
        | ModelError::Malformed { .. }
        | ModelError::Prevented { .. }
        | ModelError::NotFound { .. } => return None,
    })
}

/// [`CmdError::from`] with the records of a model error named in words on `tx`'s model: a device by its tag,
/// a page by its folio, as a command's refusal names them; a record `tx` does not hold (one the refused step created)
/// by its kind.
pub(crate) fn worded(e: ModelError, tx: &crate::tx::TxBuilder<'_>) -> CmdError {
    match CmdError::from(e) {
        CmdError::Model(e, _) => {
            let name = |k: AnyKey| match tx.row(&k) {
                Some(_) => crate::words::record(tx, k),
                None => crate::words::kind_words(k.0),
            };
            let text = model_error_text(&e, &name);
            CmdError::Model(e, text.map(Box::new))
        }
        other => other,
    }
}

/// The statement of the invariant `id` in words; `None` for an ID this build does not know.
fn invariant_text(id: &str) -> Option<Text> {
    use ew_model as i;
    Some(match id {
        i::REFS_RESOLVE => text!("refusal-inv-001"),
        i::ONE_MAIN_FUNCTION => text!("refusal-inv-002"),
        i::DEVICE_IFF_NOT_IP => text!("refusal-inv-003"),
        i::ENDPOINTS_DIFFER => text!("refusal-inv-ci-01"),
        i::REP_ONE_DEVICE => text!("refusal-inv-004"),
        i::PIN_MAP_UNIQUE => text!("refusal-inv-005"),
        i::JUNCTION_SEQUENCE => text!("refusal-inv-ci-04"),
        i::CONDUCTOR_CABLE => text!("refusal-inv-006"),
        i::TERMINAL_STRIP => text!("refusal-inv-007"),
        i::STRUCTURE_ACYCLIC => text!("refusal-inv-008"),
        i::DEVICE_ACYCLIC => text!("refusal-inv-009"),
        i::EXCLUSIVE_ASPECTS => text!("refusal-inv-010"),
        i::STRUCTURE_SAME_ASPECT => text!("refusal-inv-011"),
        i::NO_STORED_REPORT_PAGE => text!("refusal-inv-012"),
        i::IP_ONE_REPRESENTATION => text!("refusal-inv-013"),
        i::REPORT_BLOCK_FOLIO => text!("refusal-inv-014"),
        i::INHERITANCE_ACYCLIC => text!("refusal-inv-015"),
        i::ONE_OPEN_REVISION => text!("refusal-inv-016"),
        i::REVISION_LABEL_UNIQUE => text!("refusal-inv-017"),
        i::REVISION_FOUR_EYES => text!("refusal-inv-018"),
        i::REVISION_PAGE_NOTE_UNIQUE => text!("refusal-inv-019"),
        i::REVISION_IMMUTABLE => text!("refusal-inv-020"),
        i::LIB_REF_KEEP_ALIVE => text!("refusal-inv-021"),
        i::ITEM_PAGE_EXISTS => text!("refusal-inv-022"),
        i::MARKER_CONNECTIONS => text!("refusal-inv-023"),
        i::FLUID_LINES => text!("refusal-inv-024"),
        i::DRIVES_TARGET => text!("refusal-inv-025"),
        i::SECTION_STRUCTURE_ASPECT => text!("refusal-inv-026"),
        i::PART_USES_APART => text!("refusal-inv-027"),
        _ => return None,
    })
}

/// A parameter that does not deserialise, by key: the words of **the one function that makes words of a serde error**,
/// which every place that shows one to a person calls. A type of this workspace that refused the value inside its own
/// `Deserialize` is worded by its own error first ([`ew_schema::refused_cause`], [`cause_text`]); any other message is
/// serde's sentence, what it got and the expected value in words where serde names a plain kind (a number by its kind,
/// not its Rust type), any other part as serde writes it, and a foreign type's own message framed as the reader's
/// words.
pub fn serde_error_text(e: &serde_json::Error) -> Text {
    let full = e.to_string();
    let at = format!(" at line {} column {}", e.line(), e.column());
    let (body, place) = match full.strip_suffix(&at) {
        Some(body) if e.line() > 0 => (body, Some((e.line(), e.column()))),
        _ => (full.as_str(), None),
    };
    let words = match ew_schema::refused_cause(body) {
        Some(cause) => cause_text(&cause),
        None => serde_message_text(body),
    };
    match place {
        Some((line, column)) => text!("refusal-serde-at", words, line.to_string(), column.to_string()),
        None => words,
    }
}

/// The most characters of a value or a name of the parameters that a refusal quotes.
const QUOTE_CHARS: usize = 256;

/// `s` clipped to [`QUOTE_CHARS`] characters, then `…`: a refusal never quotes a long parameter whole.
fn clip(s: &str) -> String {
    let mut chars = s.chars();
    let mut out: String = chars.by_ref().take(QUOTE_CHARS).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

/// [`serde_error_text`] of a message without its position; a value or a name it quotes is clipped ([`clip`]).
fn serde_message_text(m: &str) -> Text {
    let pair = |rest: &str| {
        rest.rsplit_once(", expected ")
            .map(|(a, b)| (clip(a), b.to_owned()))
    };
    let named = |rest: &str, tail: &str| rest.strip_suffix(tail).map(clip);
    if let Some((got, want)) = m.strip_prefix("invalid type: ").and_then(pair) {
        return text!("refusal-serde-invalid-type", serde_got(&got), serde_want(&want));
    }
    if let Some((got, want)) = m.strip_prefix("invalid value: ").and_then(pair) {
        return text!("refusal-serde-invalid-value", serde_got(&got), serde_want(&want));
    }
    if let Some((n, want)) = m.strip_prefix("invalid length ").and_then(pair) {
        return text!("refusal-serde-invalid-length", n, serde_want(&want));
    }
    if let Some(rest) = m.strip_prefix("unknown variant `") {
        if let Some((name, want)) = rest.split_once("`, expected ") {
            return text!("refusal-serde-unknown-variant", clip(name), want);
        }
        if let Some(name) = named(rest, "`, there are no variants") {
            return text!("refusal-serde-unknown-variant-none", name);
        }
    }
    if let Some(rest) = m.strip_prefix("unknown field `") {
        if let Some((name, want)) = rest.split_once("`, expected ") {
            return text!("refusal-serde-unknown-field", clip(name), want);
        }
        if let Some(name) = named(rest, "`, there are no fields") {
            return text!("refusal-serde-unknown-field-none", name);
        }
    }
    if let Some(name) = m.strip_prefix("missing field `").and_then(|r| named(r, "`")) {
        return text!("refusal-serde-missing-field", name);
    }
    if let Some(name) = m.strip_prefix("duplicate field `").and_then(|r| named(r, "`")) {
        return text!("refusal-serde-duplicate-field", name);
    }
    // A type's own message (`Error::custom`): the reader's words, framed as its.
    text!("refusal-serde-said", clip(m))
}

/// What serde got (its `Unexpected`), in words where it is a plain kind.
fn serde_got(got: &str) -> ew_l10n::TextArg {
    let value = |prefix: &str| got.strip_prefix(prefix).map(str::to_owned);
    if let Some(v) = value("string ") {
        return text!("refusal-serde-got-string", v).into();
    }
    if let Some(v) = value("integer ") {
        return text!("refusal-serde-got-integer", v).into();
    }
    if let Some(v) = value("floating point ") {
        return text!("refusal-serde-got-float", v).into();
    }
    if let Some(v) = value("boolean ") {
        return text!("refusal-serde-got-boolean", v).into();
    }
    match got {
        "null" => text!("refusal-serde-got-null").into(),
        "sequence" => text!("refusal-serde-got-sequence").into(),
        "map" => text!("refusal-serde-got-map").into(),
        other => other.into(),
    }
}

/// What serde expected, in words where it is a plain kind; a Rust type it names alone (`struct NumberingSettings`, a
/// tagged enum) as the JSON object it reads from.
fn serde_want(want: &str) -> ew_l10n::TextArg {
    let rust_object = ["struct ", "internally tagged enum ", "adjacently tagged enum "]
        .iter()
        .any(|p| want.strip_prefix(p).is_some_and(|name| !name.contains(' ')));
    match want {
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" => {
            text!("refusal-serde-want-whole").into()
        }
        "f32" | "f64" => text!("refusal-serde-want-number").into(),
        "a string" => text!("refusal-serde-want-string").into(),
        "a boolean" => text!("refusal-serde-want-boolean").into(),
        "a sequence" => text!("refusal-serde-want-sequence").into(),
        "a map" => text!("refusal-serde-want-map").into(),
        _ if rust_object => text!("refusal-serde-want-map").into(),
        // The types of this workspace, by what their readers expect.
        ew_ids::ID_EXPECTED => text!("refusal-serde-want-id").into(),
        ew_mltext::IDENT_EXPECTED => text!("refusal-serde-want-ident").into(),
        ew_mltext::LANGTAG_EXPECTED => text!("refusal-serde-want-langtag").into(),
        ew_mltext::MLTEXT_EXPECTED => text!("refusal-serde-want-mltext").into(),
        ew_rds::ASPECT_EXPECTED => text!("refusal-serde-want-aspect").into(),
        ew_rds::LETTER_EXPECTED => text!("refusal-serde-want-letter").into(),
        ew_units::DEC3_EXPECTED => text!("refusal-serde-want-decimal").into(),
        ew_units::GRID_EXPECTED => text!("refusal-serde-want-grid").into(),
        ew_units::SAFE_INTEGER_EXPECTED => text!("refusal-serde-want-safe-integer").into(),
        ew_units::POSE_EXPECTED => text!("refusal-serde-want-pose").into(),
        other => other.into(),
    }
}

/// A parameter document that does not read into its command struct ([`ew_schema::from_value_tracked`]), as the
/// refusal of `command`: at the JSON Pointer of the offending value, in serde's words for a wrong type, a missing or
/// unknown member or an unknown variant ([`serde_error_text`]'s), else in the words of the value encoding
/// ([`schema_error_text`]).
pub fn params_error(command: &'static str, at: &str, e: &ew_schema::SchemaError) -> CmdError {
    CmdError::invalid_params(
        command,
        params_pointer(at, e),
        text!("refusal-params-detail", params_words(e)),
    )
}

/// The JSON Pointer of the value a parameter error of [`params_error`] concerns, below `at`: the place serde names,
/// and for a member the parameters do not take (serde names its object) the member itself.
pub(crate) fn params_pointer(at: &str, e: &ew_schema::SchemaError) -> String {
    let mut pointer = format!("{at}{}", e.path().unwrap_or_default());
    if let ew_schema::SchemaError::Invalid { message, .. } = e
        && let Some(rest) = message.strip_prefix("unknown field `")
        && let Some((name, _)) = rest.split_once('`')
    {
        pointer.push('/');
        pointer.push_str(&name.replace('~', "~0").replace('/', "~1"));
    }
    pointer
}

/// What a parameter error of [`params_error`] says, without its place.
pub(crate) fn params_words(e: &ew_schema::SchemaError) -> Text {
    match e {
        ew_schema::SchemaError::Invalid { message, .. } => serde_message_text(message),
        // A type of ours refused the value: the words of its own error, not the reader's message.
        ew_schema::SchemaError::Cause { cause, .. } => cause_text(cause),
        other => schema_error_text(other),
    }
}

/// A violation of the value encodings, by key: every [`ew_schema::SchemaError`], its English the
/// error's own text, but text that is not JSON, which is named by the line and column it fails at where the parser
/// gives them, never by the parser's reason. A JSON Pointer is an argument of its own key, `refusal-words-pointer`, so the window names the
/// member in words; its English is the pointer.
pub fn schema_error_text(e: &ew_schema::SchemaError) -> Text {
    use ew_schema::SchemaError as E;
    let pointer = |p: &String| text!("refusal-words-pointer", p);
    match e {
        E::Float => text!("refusal-schema-float"),
        E::IntegerOutOfRange => text!("refusal-schema-integer-range"),
        E::ReversedRect => text!("refusal-schema-reversed-rect"),
        E::InvalidDate => text!("refusal-schema-date"),
        E::InvalidHash => text!("refusal-schema-hash"),
        E::ColourCount => text!("refusal-schema-colour-count"),
        E::MissingKind => text!("refusal-schema-missing-kind"),
        E::UnknownKind(k) => text!("refusal-schema-unknown-kind", k),
        E::WrongFamily(k) => text!("refusal-schema-wrong-family", k),
        E::UnsupportedVersion {
            kind,
            found,
            expected,
        } => text!(
            "refusal-schema-version",
            *kind,
            found.to_string(),
            expected.to_string()
        ),
        // The parser's reason is serde_json's English: the text is refused at its place alone.
        E::Json { message } => match json_place(message) {
            Some((line, column)) => text!("refusal-schema-json", line, column),
            None => text!("refusal-schema-json-unplaced"),
        },
        E::DuplicateMember { path, key } => text!("refusal-schema-duplicate-member", key, pointer(path)),
        E::UnsortedList { path } => text!("refusal-schema-unsorted", pointer(path)),
        E::DuplicateKey { path, key } => text!("refusal-schema-duplicate-key", key, pointer(path)),
        // The arrangement and the slot by their names, as the symbol editor says them: they are the place.
        E::SlotListedTwice {
            arrangement, slot, ..
        } => text!("refusal-schema-slot-twice", arrangement, slot.to_string()),
        E::MalformedVariant(m) => match &m.cause {
            Some(cause) => text!(
                "refusal-schema-malformed-variant",
                &m.variant,
                pointer(&m.path),
                cause_text(cause)
            ),
            None => text!(
                "refusal-schema-malformed-variant",
                &m.variant,
                pointer(&m.path),
                &m.message
            ),
        },
        // A value the strict reader refused has serde's sentence: worded as any serde error is; a sentence of this
        // workspace's own stays as it is.
        E::Invalid { path, message } => {
            match Some(serde_message_text(message)).filter(|t| t.key() != "refusal-serde-said") {
                Some(words) if path.is_empty() => words,
                Some(words) => text!("refusal-schema-invalid", words, pointer(path)),
                None => text!("refusal-schema-invalid", message, pointer(path)),
            }
        }
        // A cause at the root of what was read (a value read alone, as Properties' row is) has no place to name.
        E::Cause { path, cause } if path.is_empty() => cause_text(cause),
        E::Cause { path, cause } => text!("refusal-schema-invalid", cause_text(cause), pointer(path)),
        E::CompanyCodeIsIec(code) => text!("refusal-schema-company-code-iec", code),
    }
}

/// The error of a type of this workspace that refused its own value ([`ew_schema::Cause`]) in words: a text's
/// ([`ident_error_text`]), a number's, an ID's, an aspect's, a letter code's, a value type of the schema's; every one by
/// its own type, never as the message of the reader that read it.
pub fn cause_text(cause: &ew_schema::Cause) -> Text {
    use ew_schema::{Cause as C, ValueCause as V};
    match cause {
        C::Text(e) => ident_error_text(e),
        C::Units(e) => units_error_text(e),
        C::Id(_) => text!("refusal-id-not-canonical"),
        C::Aspect(_) => text!("refusal-aspect-unknown"),
        C::Rds(ew_rds::RdsError::InvalidLetterCode) => text!("refusal-letter-code"),
        C::Rds(_) => text!("refusal-letter-other"),
        C::Value(V::Date) => text!("refusal-schema-date"),
        C::Value(V::Hash) => text!("refusal-schema-hash"),
        C::Value(V::ColourCount) => text!("refusal-schema-colour-count"),
        C::Value(V::ReversedRect) => text!("refusal-schema-reversed-rect"),
        C::Value(V::Rgb(s)) => text!("refusal-schema-rgb", clip(s)),
        C::Value(V::Digest(s)) => text!("refusal-schema-digest", clip(s)),
        C::Value(V::ConflictShape) => text!("refusal-schema-conflict-shape"),
        C::Schema(e) => schema_error_text(e),
    }
}

/// A number that is refused ([`ew_units::UnitsError`]), by key: every reason in words, a reason of a newer `ew-units`
/// (the type is non-exhaustive) as "not a valid number".
fn units_error_text(e: &ew_units::UnitsError) -> Text {
    use ew_units::UnitsError as U;
    match e {
        U::IntegerOutOfRange => text!("refusal-units-integer-range"),
        U::ZeroGrid => text!("refusal-units-grid-zero"),
        U::GridTooFine => text!("refusal-units-grid-too-fine"),
        U::UnreducedGrid => text!("refusal-units-grid-unreduced"),
        U::NotUnitQuaternion => text!("refusal-units-not-unit-quaternion"),
        U::NotSignNormalized => text!("refusal-units-not-sign-normalised"),
        U::InvalidDecimal => text!("refusal-units-decimal-invalid"),
        U::NonCanonicalDecimal => text!("refusal-units-decimal-canonical"),
        U::DecimalOverflow => text!("refusal-units-decimal-range"),
        U::DuplicateGridMember => text!("refusal-units-grid-member-twice"),
        U::DuplicatePoseMember => text!("refusal-units-pose-member-twice"),
        _ => text!("refusal-units-other"),
    }
}

/// The line and column of serde_json's message (`… at line 1 column 7`).
fn json_place(message: &str) -> Option<(String, String)> {
    let (_, place) = message.rsplit_once(" at line ")?;
    let (line, column) = place.split_once(" column ")?;
    let number = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.to_owned());
    Some((number(line)?, number(column)?))
}

/// An identifier or a multilingual text that is refused, by key: every [`ew_mltext::TextError`],
/// its English the error's own text; a reason this function does not know yet in general words.
pub fn ident_error_text(e: &ew_mltext::TextError) -> Text {
    use ew_mltext::TextError as E;
    match e {
        E::InvalidLangTag => text!("refusal-ident-lang-tag"),
        E::NonCanonicalLangTag => text!("refusal-ident-lang-tag-canonical"),
        E::NotNfc => text!("refusal-ident-not-nfc"),
        E::EmptyIdent => text!("refusal-ident-empty"),
        E::SurroundingWhitespace => text!("refusal-ident-whitespace"),
        E::ControlCharacter => text!("refusal-ident-control"),
        E::EmptyLanguageText => text!("refusal-ident-empty-language"),
        E::NoLanguages => text!("refusal-ident-no-languages"),
        E::UnsortedLanguages => text!("refusal-ident-unsorted-languages"),
        // A reason of a newer `ew-mltext` (the type is non-exhaustive), until it has words of its own.
        _ => text!("refusal-ident-other"),
    }
}

/// An address text (`start` false) or a module-start text (`start` true) of `profile` that does not parse, by key:
/// the profile not at hand, else the text with an example of the field's area `area` in the profile's notation. Its
/// English is the text of `ew_derive::parse_plc_address` and `ew_derive::parse_plc_start`.
pub(crate) fn plc_text_refusal(
    at_hand: &[std::sync::Arc<ew_plcaddr::AddressProfile>],
    profile: &str,
    typed: &str,
    (start, area): (bool, ew_plcaddr::Area),
) -> Text {
    match ew_derive::pinned_profile(at_hand, profile) {
        None if start => text!("refusal-plc-start-profile-gone", profile),
        None => text!("refusal-plc-address-profile-gone", profile),
        Some(p) if !p.absolute => text!("refusal-plc-tag-based", profile),
        Some(p) if start => text!(
            "refusal-plc-start-text",
            typed,
            ew_derive::start_address_example(&p, area)
        ),
        Some(p) => text!(
            "refusal-plc-address-text",
            typed,
            ew_derive::address_example(&p, area)
        ),
    }
}

/// A carrier path that is refused, by key: every [`ew_derive::layout::PathError`], its English the
/// error's own text.
pub fn path_error_text(e: &ew_derive::layout::PathError) -> Text {
    use ew_derive::layout::PathError as E;
    match e {
        E::RailPoints(n) => text!("refusal-carrier-rail-points", n.to_string()),
        E::DuctPoints(n) => text!("refusal-carrier-duct-points", n.to_string()),
        E::ZeroLength(i) => text!("refusal-carrier-zero-length", i.to_string()),
        E::Diagonal(i) => text!("refusal-carrier-diagonal", i.to_string()),
    }
}

/// An image the asset gate refuses, by key: every [`ew_schema::AssetError`]; for an SVG refused by the rejecter, what
/// was found and how to export the file again (the one wording of a hazard).
pub fn asset_error_text(e: &ew_schema::AssetError) -> Text {
    use ew_schema::{AssetError as E, SvgHazard as H};
    match e {
        E::UnknownFormat => text!("refusal-asset-unknown-format"),
        E::TooLarge { format, len, limit } => text!(
            "refusal-asset-too-large",
            format.ext(),
            len.to_string(),
            limit.to_string()
        ),
        E::TooManyNodes => text!(
            "refusal-asset-too-many-nodes",
            ew_schema::MAX_SVG_NODES.to_string()
        ),
        E::TooManyPixels {
            format,
            width,
            height,
        } => text!(
            "refusal-asset-too-many-pixels",
            format.ext(),
            width.to_string(),
            height.to_string(),
            ew_schema::MAX_RASTER_PIXELS.to_string()
        ),
        E::Damaged(format) => text!("refusal-asset-damaged", format.ext()),
        E::Base64 => text!("refusal-asset-base64"),
        E::UnsafeSvg(h) => {
            let found = match h {
                H::NotUtf8 => text!("refusal-asset-svg-not-utf8"),
                H::DoctypeSubset => text!("refusal-asset-svg-doctype-subset"),
                H::Entity => text!("refusal-asset-svg-entity"),
                H::Script => text!("refusal-asset-svg-script"),
                H::EventAttribute => text!("refusal-asset-svg-event-attribute"),
                H::ForeignObject => text!("refusal-asset-svg-foreign-object"),
                H::ExternalReference => text!("refusal-asset-svg-external-reference"),
                H::Malformed => text!("refusal-asset-svg-malformed"),
                H::TooComplex => text!("refusal-asset-svg-too-complex"),
                H::HugeNumber => text!("refusal-asset-svg-huge-number"),
                H::Unsupported => text!("refusal-asset-svg-unsupported"),
            };
            let advice = match h {
                H::NotUtf8 | H::Malformed => text!("refusal-asset-advice-plain-utf8"),
                H::DoctypeSubset | H::Entity => text!("refusal-asset-advice-editing-data"),
                H::Script | H::EventAttribute => text!("refusal-asset-advice-no-code"),
                H::ForeignObject => text!("refusal-asset-advice-html"),
                H::ExternalReference => text!("refusal-asset-advice-self-contained"),
                H::TooComplex => text!("refusal-asset-advice-simplify"),
                H::HugeNumber => text!("refusal-asset-advice-scale"),
                H::Unsupported => text!("refusal-asset-advice-flatten"),
            };
            text!("refusal-asset-unsafe-svg", found, advice)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` with each quote mark one: a worded refusal quotes a value in curly double quotes (doc 16 §12) where the
    /// source's English writes backticks or straight quotes; the words are the same.
    fn quotes_alike(text: impl AsRef<str>) -> String {
        text.as_ref().replace(['`', '"', '“', '”'], "\"")
    }

    /// Every rule of the model's invariant catalogue has its statement in words, so its refusal reads as its
    /// siblings' do, never as the code and the English message of the model error.
    #[test]
    fn every_invariant_has_its_words() {
        let without: Vec<&str> = ew_model::RULES
            .iter()
            .map(|r| r.id)
            .filter(|id| invariant_text(id).is_none())
            .collect();
        assert!(without.is_empty(), "{without:?}");
    }

    /// Every asset refusal but an SVG hazard's keyed English is the error's own text, byte for byte.
    #[test]
    fn every_asset_refusal_keeps_its_english() {
        use ew_schema::{AssetError as E, AssetFormat as F};
        let errors = vec![
            E::UnknownFormat,
            E::TooLarge {
                format: F::Png,
                len: 9,
                limit: 8,
            },
            E::TooManyNodes,
            E::TooManyPixels {
                format: F::Jpeg,
                width: 70_000,
                height: 2,
            },
            E::Damaged(F::Png),
            E::Base64,
        ];
        for e in &errors {
            assert_eq!(asset_error_text(e).english(), e.to_string());
        }
    }

    /// A model error carries its text by key beside it, its records by their kind where no model is at hand;
    /// its printed form is the model error's, as before; an error only a defect reaches has no text.
    #[test]
    fn a_model_error_carries_its_text_by_key() {
        use ew_schema::{AnyId, Kind};
        let id = AnyId::from_uuid(ew_ids::Uuid::nil());
        let referenced = ModelError::Referenced {
            link: "terminal.strip".into(),
            target: (Kind::Device, id),
            referrer: (Kind::Device, id),
        };
        let invariant = ModelError::Invariant {
            id: ew_model::REVISION_LABEL_UNIQUE,
            message: "m".into(),
            keys: vec![(Kind::Revision, id)],
        };
        let malformed = ModelError::Malformed {
            key: (Kind::Device, id),
            reason: "r",
        };
        let texts: Vec<(String, Option<String>)> = [referenced, invariant, malformed]
            .into_iter()
            .map(|m| {
                let printed = m.to_string();
                match CmdError::from(m) {
                    CmdError::Model(m, text) => {
                        assert_eq!(m.to_string(), printed);
                        (printed, text.map(|t| t.english()))
                    }
                    other => panic!("{other:?}"),
                }
            })
            .collect();
        let words: Vec<Option<&str>> = texts.iter().map(|(_, t)| t.as_deref()).collect();
        assert_eq!(
            words,
            [
                Some("a device cannot be removed: a device still names it"),
                Some("this would break the rule that revision labels are unique (a revision)"),
                None,
            ]
        );
    }

    /// A record the model does not hold (one the refused step created) is named by its kind, not as
    /// "a device that is not in the project"; the printed form stays the model error's.
    #[test]
    fn a_record_the_model_lacks_is_named_by_its_kind() {
        use ew_schema::{AnyId, Kind};
        let project = serde_json::from_str(
            r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
        )
        .expect("project");
        let model = ew_model::Model::new(project);
        let mut ids = ew_ids::SystemSource;
        let tx = crate::tx::TxBuilder::new(&model, &mut ids);
        let id = AnyId::from_uuid(ew_ids::Uuid::nil());
        let invariant = ModelError::Invariant {
            id: ew_model::EXCLUSIVE_ASPECTS,
            message: "m".into(),
            keys: vec![(Kind::Device, id)],
        };
        let printed = invariant.to_string();
        match worded(invariant, &tx) {
            CmdError::Model(m, text) => {
                assert_eq!(m.to_string(), printed);
                assert_eq!(
                    text.map(|t| t.english()).as_deref(),
                    Some(
                        "this would break the rule that a device is at most one of a terminal, a strip and a cable (a device)"
                    )
                );
            }
            other => panic!("{other:?}"),
        }
    }

    /// Serde's errors keep their English through their keys, a position included; a plain kind is worded (a number
    /// by its kind, not its Rust type; a struct as a map), any other part kept as serde writes it.
    #[test]
    fn every_serde_refusal_keeps_its_english() {
        #[derive(serde::Deserialize, Debug)]
        #[serde(deny_unknown_fields)]
        #[allow(dead_code)]
        struct S {
            n: u32,
            b: bool,
            s: String,
            l: Vec<u8>,
            e: Option<E>,
        }
        #[derive(serde::Deserialize, Debug)]
        #[allow(dead_code)]
        enum E {
            A,
            B,
        }
        let cases = [
            serde_json::json!({"n": "x", "b": true, "s": "", "l": []}),
            serde_json::json!({"n": -1, "b": true, "s": "", "l": []}),
            serde_json::json!({"n": 1.5, "b": true, "s": "", "l": []}),
            serde_json::json!({"n": 1, "b": null, "s": "", "l": []}),
            serde_json::json!({"n": 1, "b": true, "s": 5, "l": []}),
            serde_json::json!({"n": 1, "b": true, "s": "", "l": {}}),
            serde_json::json!({"n": 1, "b": "yes", "s": "", "l": []}),
            serde_json::json!({"n": 1, "b": true, "s": "", "l": [], "e": "C"}),
            serde_json::json!({"n": 1, "b": true, "s": "", "l": [], "z": 1}),
            serde_json::json!({"n": 1, "b": true, "s": ""}),
            serde_json::json!([1, true]),
        ];
        let mut keys = Vec::new();
        for case in cases {
            let e = serde_json::from_value::<S>(case).unwrap_err();
            let t = serde_error_text(&e);
            // serde's own English, a whole number in words where serde names its Rust type.
            assert_eq!(
                quotes_alike(t.english()),
                quotes_alike(e.to_string().replace("expected u32", "expected a whole number"))
            );
            keys.push(t.key());
        }
        let e = serde_json::from_str::<S>("{\"n\": 1, \"n\": 2}").unwrap_err();
        assert_eq!(
            quotes_alike(serde_error_text(&e).english()),
            quotes_alike(e.to_string())
        );
        assert_eq!(serde_error_text(&e).key(), "refusal-serde-at");
        // A struct serde names by its Rust type is the object it reads from.
        let e = serde_json::from_value::<S>(serde_json::json!(12)).unwrap_err();
        assert_eq!(
            serde_error_text(&e).english(),
            "invalid type: integer `12`, expected a map"
        );
        assert_eq!(
            keys,
            [
                "refusal-serde-invalid-type",
                "refusal-serde-invalid-value",
                "refusal-serde-invalid-type",
                "refusal-serde-invalid-type",
                "refusal-serde-invalid-type",
                "refusal-serde-invalid-type",
                "refusal-serde-invalid-type",
                "refusal-serde-unknown-variant",
                "refusal-serde-unknown-field",
                "refusal-serde-missing-field",
                "refusal-serde-invalid-length",
            ]
        );
    }

    /// Every encoding error, identifier error and carrier path error keeps its English through its key, but text that
    /// is not JSON, which is named by its place alone.
    #[test]
    fn every_parse_refusal_keeps_its_english() {
        use ew_schema::{MalformedVariant, SchemaError as S};
        let schema = [
            S::Float,
            S::IntegerOutOfRange,
            S::ReversedRect,
            S::InvalidDate,
            S::InvalidHash,
            S::ColourCount,
            S::MissingKind,
            S::UnknownKind("x".into()),
            S::WrongFamily("x".into()),
            S::UnsupportedVersion {
                kind: "device",
                found: 9,
                expected: 1,
            },
            S::DuplicateMember {
                path: "/a".into(),
                key: "k".into(),
            },
            S::UnsortedList { path: "/a/1".into() },
            S::DuplicateKey {
                path: "/a/1".into(),
                key: "k".into(),
            },
            S::SlotListedTwice {
                path: "/a/slots/1".into(),
                arrangement: "full".into(),
                slot: 2,
            },
            S::MalformedVariant(MalformedVariant {
                path: "/a".into(),
                variant: "v".into(),
                message: "m".into(),
                cause: None,
            }),
            S::MalformedVariant(MalformedVariant {
                path: "/a".into(),
                variant: "v".into(),
                message: ew_mltext::TextError::NotNfc.to_string(),
                cause: Some(ew_schema::Cause::Text(ew_mltext::TextError::NotNfc)),
            }),
            S::Invalid {
                path: "/a".into(),
                message: "m".into(),
            },
            S::Cause {
                path: "/a".into(),
                cause: ew_schema::Cause::Text(ew_mltext::TextError::NotNfc),
            },
            S::CompanyCodeIsIec("RD".into()),
        ];
        for e in &schema {
            assert_eq!(
                quotes_alike(schema_error_text(e).english()),
                quotes_alike(e.to_string())
            );
        }
        // A type's own message reads as the reader's words, never bare (review pass 4).
        let custom = <serde_json::Error as serde::de::Error>::custom("a decimal has at most three places");
        let said = serde_error_text(&custom);
        assert_eq!(said.key(), "refusal-serde-said");
        assert_eq!(
            said.english(),
            "the reader says: a decimal has at most three places"
        );
        // Text that is not JSON is named by its place: serde_json's reason is never passed on.
        let e = ew_schema::parse_value("abc").unwrap_err();
        assert_eq!(
            schema_error_text(&e).english(),
            "not valid JSON at line 1 column 1"
        );
        use ew_mltext::TextError as T;
        for e in [
            T::InvalidLangTag,
            T::NonCanonicalLangTag,
            T::NotNfc,
            T::EmptyIdent,
            T::SurroundingWhitespace,
            T::ControlCharacter,
            T::EmptyLanguageText,
            T::NoLanguages,
            T::UnsortedLanguages,
        ] {
            assert_eq!(
                quotes_alike(ident_error_text(&e).english()),
                quotes_alike(e.to_string())
            );
        }
        use ew_derive::layout::PathError as P;
        for e in [
            P::RailPoints(3),
            P::DuctPoints(1),
            P::ZeroLength(0),
            P::Diagonal(2),
        ] {
            assert_eq!(
                quotes_alike(path_error_text(&e).english()),
                quotes_alike(e.to_string())
            );
        }
    }

    /// An address or a start text that does not parse, and a profile not at hand, keep the parsers' English.
    /// A value one of this workspace's types refuses names what its reader expects in words, not in the reader's
    /// own English ("a canonical decimal string", "an integer within ±(2^53 - 1)").
    #[test]
    fn a_type_of_ours_is_named_by_what_its_reader_expects() {
        let decimal = serde_json::from_str::<ew_units::Dec3>("0.5").unwrap_err();
        let words = serde_error_text(&decimal).english();
        assert!(words.contains("a decimal number written as a text"), "{words}");
        assert!(!words.contains(ew_units::DEC3_EXPECTED), "{words}");
        let id = serde_json::from_str::<ew_ids::Id<()>>("1").unwrap_err();
        let words = serde_error_text(&id).english();
        assert!(words.contains("an ID: a UUID in lower case"), "{words}");
    }

    /// A value the strict reader refused carries serde's sentence; it is worded as any serde error is, with its place
    /// where it has one.
    #[test]
    fn a_value_the_strict_reader_refused_is_worded_as_a_serde_error() {
        let message = "invalid type: integer `5`, expected a string".to_owned();
        let alone = ew_schema::SchemaError::Invalid {
            path: String::new(),
            message: message.clone(),
        };
        assert_eq!(schema_error_text(&alone).key(), "refusal-serde-invalid-type");
        let placed = ew_schema::SchemaError::Invalid {
            path: "/title".to_owned(),
            message,
        };
        let text = schema_error_text(&placed);
        assert_eq!(text.key(), "refusal-schema-invalid");
        assert!(
            matches!(&text.args()[0], ew_l10n::TextArg::Text(t) if t.key() == "refusal-serde-invalid-type"),
            "{text:?}"
        );
    }

    #[test]
    fn the_plc_text_refusals_keep_their_english() {
        let at_hand = ew_derive::builtin_profiles();
        let profile = ew_derive::default_profile();
        for (profile, typed) in [(profile.as_str(), "X9"), ("nope@1", "Q1")] {
            for area in [ew_plcaddr::Area::I, ew_plcaddr::Area::Q] {
                let e = ew_derive::parse_plc_address(at_hand, profile, area, typed).unwrap_err();
                assert_eq!(
                    quotes_alike(plc_text_refusal(at_hand, profile, typed, (false, area)).english()),
                    quotes_alike(e)
                );
                let e = ew_derive::parse_plc_start(at_hand, profile, area, typed).unwrap_err();
                assert_eq!(
                    quotes_alike(plc_text_refusal(at_hand, profile, typed, (true, area)).english()),
                    quotes_alike(e)
                );
            }
        }
    }
}
