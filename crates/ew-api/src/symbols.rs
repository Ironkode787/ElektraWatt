// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Symbol authoring shared by the window and data-driven tools. Drafts are not project records.
//! Publishing uses the existing library writer; the project/library format is unchanged.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;

use ew_ids::{Id, IdSource, Uuid, v5};
pub use ew_mltext::{Ident, LangTag, MlText, MlTextView, ident};
pub use ew_scene::page::{PIN_TEXT_GAP, pin_text_place, symbol_pin_text_place};
pub use ew_scene::symbol::{SymbolGeometry, TextSource, lower};
pub use ew_schema as schema;
use ew_schema::{FnDef, LibCopy, LibDocument, LibRef, Sha256, SymbolDef};
pub use ew_text::TextStyleTable;
pub use ew_units as units;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::library::{LibraryError, Registry, WriteReport};

/// Authoring interchange version, independent of the released project format.
pub const FORMAT: &str = "ew.symbol/1";
/// Maximum authoring document size before parsing.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// Maximum number of primitives or connection points in an editable symbol.
pub const MAX_ITEMS: usize = 4096;
/// Stable namespace for a draft's temporary references, never a user identity.
pub const DRAFT_LIBRARY: Uuid = Uuid::from_u128(0x791cacd0_f0e4_57af_b580_b364458b9452);

/// A portable draft. Unknown members of the underlying format objects survive editing.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolDraft {
    /// Must be `ew.symbol/1`.
    pub format: String,
    /// Stable human key. The item IDs are the draft's `identity`, not derived from the key.
    pub key: String,
    /// Semantic version; changing published content requires a new version.
    pub version: String,
    /// The library items this draft publishes. Absent: the first publication mints them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<DraftIdentity>,
    /// Drawing, pins, text and anchor in the existing format's integer nanometres.
    pub symbol: SymbolDef,
    /// Electrical semantics, including printed pin designations.
    pub function: FnDef,
    /// An assigned existing function definition. Absent: publish an owned definition with the symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_ref: Option<LibRef>,
    /// Import limitations, retained in the portable draft for review.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_notes: Vec<String>,
    /// Detailed source-reader findings, preserved for review and automated correction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_details: Vec<ImportDetail>,
    /// Explicit author acknowledgement of EPLAN geometry, function and source-term limitations.
    #[serde(default)]
    pub import_reviewed: bool,
}

/// The item IDs of a draft's library records, one per kind: UUIDv7s minted at the draft's first
/// publication, and kept only by a draft that comes from those items under their key. A draft whose key differs from
/// the key the target library holds for them publishes new items instead.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftIdentity {
    /// The symbol's item ID.
    #[schemars(with = "String")]
    pub symbol: Id<SymbolDef>,
    /// The owned function definition's item ID; absent until the draft publishes one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub fndef: Option<Id<FnDef>>,
}

/// A source-reader finding: its code, and what was changed or omitted as a message kind with its arguments, which the
/// program words in the reader's language ([`ImportDetail::words`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportDetail {
    /// Stable source-reader diagnostic code.
    pub code: String,
    /// What was changed or omitted as a sentence in English: only a draft an older build saved holds one (an import
    /// leaves it empty), and it is shown as it was saved; an import writes the `kind` and the `args` instead.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    /// What was changed or omitted: the name of the message kind (`qet-element-unsupported`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The arguments of the message kind by name: a value of the source file or a number.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub args: std::collections::BTreeMap<String, ew_schema::RunArg>,
    /// Source line when available.
    pub line: Option<u32>,
}

impl ImportDetail {
    /// The finding in the words of `lang` (`en-GB` or `nl-NL`): the program's text for its kind and arguments, else the
    /// sentence an older build saved, as it was saved.
    pub fn words(&self, lang: &str) -> String {
        ew_checks::rules::imp::stored_text(self.kind.as_deref(), &self.message, &self.args)
            .map_or_else(String::new, |text| crate::import::text_in(&text, lang))
    }
}

/// A validation message with a stable code, field path and localisable arguments.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Issue {
    /// Localisation key; also the machine-readable code.
    pub code: &'static str,
    /// JSON pointer in the draft.
    pub path: String,
    /// Human-readable record name or offending value, never an opaque record ID.
    pub detail: String,
}

/// Authoring errors leave both draft and target unchanged.
#[derive(Debug)]
pub enum Error {
    /// A refusal of the readers and importers in words: input that is malformed, unsupported, or over a resource
    /// bound.
    Refused(crate::Text),
    /// A reader's or the system's own message about the input (an operating system's error), not in the program's
    /// words.
    Input(String),
    /// The input is over a bound of the reader: what the bound counts and the most it takes ([`limit_text`]).
    Limit {
        /// What the bound counts: the input's size, a symbol's graphics.
        what: ew_interop_api::LimitWhat,
        /// The most it takes, in bytes or in things by `what`.
        max: u64,
    },
    /// The text is no JSON document a draft is read from: the strict reader's typed error, with its line and column
    /// or the member it names ([`crate::schema_error_text`]).
    Schema(ew_schema::SchemaError),
    /// Publication refused by editor validation.
    Invalid(Vec<Issue>),
    /// The existing library writer refused the operation.
    Library(LibraryError),
    /// The target library holds this key for another item of the kind: the draft does not come from it.
    KeyTaken {
        /// The symbol's key, or its owned function definition's.
        key: String,
        /// Whether the function definition's key is taken rather than the symbol's.
        function: bool,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // In the command line's words: a text of another crate's catalogue (an importer's refusal) by its own.
            Self::Refused(t) => {
                f.write_str(&crate::import::text_in(t, ew_checks::messages::DEFAULT_LANGUAGE))
            }
            Self::Input(s) => f.write_str(s),
            Self::Limit { what, max } => f.write_str(&crate::import::text_in(
                &limit_text(*what, *max),
                ew_checks::messages::DEFAULT_LANGUAGE,
            )),
            Self::Schema(e) => f.write_str(&crate::import::text_in(
                &crate::schema_error_text(e),
                ew_checks::messages::DEFAULT_LANGUAGE,
            )),
            Self::Invalid(v) => {
                for (i, issue) in v.iter().enumerate() {
                    if i != 0 {
                        f.write_str("; ")?;
                    }
                    write!(f, "{} at {}: {}", issue.code, issue.path, issue.detail)?;
                }
                Ok(())
            }
            Self::Library(e) => e.fmt(f),
            Self::KeyTaken { key, function: false } => write!(
                f,
                "The library already holds a different symbol with the key {key}. Choose another key."
            ),
            Self::KeyTaken { key, function: true } => write!(
                f,
                "The library already holds a different function definition with the key {key}. Choose another \
                 symbol key."
            ),
        }
    }
}
impl std::error::Error for Error {}

/// A refusal of an importer in words: its message kind and arguments, which the window words in its language.
fn refused(e: ew_interop_api::ImportError) -> Error {
    Error::Refused(crate::import::Refusal::Import(e).text())
}

/// A bound of a symbol reader exceeded, in words: what it counts and the most it takes, a size as a size ("4 MiB"), a
/// count as a count, as every importer's limit is worded.
pub fn limit_text(what: ew_interop_api::LimitWhat, max: u64) -> crate::Text {
    crate::import::Refusal::Import(ew_interop_api::ImportError::limit(what, max)).text()
}

/// More graphics or connection points than a symbol may have ([`MAX_ITEMS`]).
pub fn too_many_items() -> Error {
    Error::Limit {
        what: ew_interop_api::LimitWhat::SymbolGraphics,
        max: MAX_ITEMS as u64,
    }
}

fn input(e: impl std::fmt::Display) -> Error {
    Error::Input(e.to_string())
}

/// Why the document `value` is no draft, in words where the format names the cause: a slot an arrangement lists twice
/// (by the arrangement and the slot), a set or keyed list out of its order or with an element twice, a value that a type
/// of the workspace refuses by its own error, each with its place in the document. The document is read again as the
/// strict reader reads a record, which keeps the typed error serde's message leaves out. **The refusal of the first read
/// stands** (`None`) unless this read names one of these: where it succeeds or names anything else, the reader's own
/// message is what the person is told.
fn typed_refusal(value: &Value) -> Option<Error> {
    use ew_schema::SchemaError as S;
    match ew_schema::from_value_open::<SymbolDraft>(value).err()? {
        e @ (S::Cause { .. }
        | S::SlotListedTwice { .. }
        | S::UnsortedList { .. }
        | S::DuplicateKey { .. }
        | S::MalformedVariant(ew_schema::MalformedVariant { cause: Some(_), .. })) => {
            Some(Error::Refused(crate::schema_error_text(&e)))
        }
        _ => None,
    }
}

/// A refusal of the EPLAN reader, which refuses by a key: a bound's as the importers' limits are worded, with the
/// limit and its value; another as this crate's text of that key (`eplan-…`); any other error of the reader as its own
/// message. An archive's entry it names (by its name, why or twice) is worded as the importers' refusals are.
fn eplan_refusal(e: impl Into<ew_import_eplan::ReadError>) -> Error {
    let e = match e.into() {
        ew_import_eplan::ReadError::Key(key) => key,
        ew_import_eplan::ReadError::Refused(e) => return refused(e),
    };
    if let Some((what, value)) = ew_import_eplan::limit_of(&e) {
        return refused(ew_interop_api::ImportError::limit(what, value));
    }
    match crate::TEXTS.iter().find(|(key, _)| *key == e) {
        Some((key, english)) => Error::Refused(crate::Text::checked_by_macro(
            key,
            english,
            Some(crate::catalogue),
            Vec::new(),
        )),
        None => Error::Input(e),
    }
}

/// What a symbol import returns through the front door: its drafts, or its own refusal.
struct Drafts(Result<Vec<SymbolDraft>, Error>);

impl crate::import::FrontDoorOutput for Drafts {}

/// One symbol import through the front door under `Limits::element_definition()`: the sizes of
/// its inputs are checked before `run`, a size over the preset refused in the importer's words, which name the limit
/// and its value, and a panic in `run` is refused in words, so the window keeps its draft. `file` names the source.
fn front_door(
    file: &str,
    sizes: &[u64],
    run: impl FnOnce() -> Result<Vec<SymbolDraft>, Error>,
) -> Result<Vec<SymbolDraft>, Error> {
    use crate::import::Limits;
    match crate::import::front_door(file, sizes, &Limits::element_definition(), None, || {
        Ok(Drafts(run()))
    }) {
        Ok(Drafts(drafts)) => drafts,
        // The limit it is over, or the stop of an importer, in its one set of words.
        Err(refusal) => Err(Error::Refused(refusal.text())),
    }
}

impl crate::Session {
    /// Fork an embedded symbol (including a QET import), falling back to installed libraries.
    ///
    /// # Errors
    /// The source or its function definition is unavailable.
    pub fn symbol_draft(&self, source: &str, key: &str) -> Result<SymbolDraft, Error> {
        let q = self.query();
        if let Some((_, s)) = q.symbols().iter().find(|(id, s)| {
            id.to_string() == source || s.item.meta.key.as_ref().is_some_and(|k| k.as_str() == source)
        }) {
            let r = &s.item.fndef;
            let id = v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
            let function = q
                .fndefs()
                .get(id)
                .ok_or_else(|| Error::Refused(text!("symbol-function-required")))?;
            let mut d = SymbolDraft::new(key, key)?;
            d.identity = kept_identity(s, function, key);
            d.symbol = s.item.clone();
            d.function = function.item.clone();
            d.symbol.meta.key = Some(key.parse().map_err(input)?);
            return Ok(d);
        }
        SymbolDraft::from_library(self.libraries(), source, key)
    }
}

/// A polyline that says whether it is closed, as an earlier version drew it and its exported drafts hold it, is the open
/// polyline or the closed polygon it says: only a polygon has that member.
fn read_closed(shape: &mut schema::Primitive) {
    let schema::Primitive::Polyline(line) = shape else {
        return;
    };
    if line.extra.remove("closed") == Some(Value::Bool(true)) {
        *shape = schema::Primitive::Polygon(schema::PolygonPrim {
            points: std::mem::take(&mut line.points),
            closed: true,
            stroke: line.stroke.take(),
            fill: None,
            extra: std::mem::take(&mut line.extra),
        });
    }
}

/// The starter function of key `key` (`ew.fn.coil`), as What it is sets it on a drawing.
pub fn starter_function(key: &str) -> Option<&'static ew_schema::FnDef> {
    crate::output::starter_fndef_by_key(key).map(|c| &c.item)
}

/// The key of the starter function `r` names (`ew.fn.coil`), any version; `None` for another library's.
pub fn starter_function_key(r: &LibRef) -> Option<&'static str> {
    crate::output::starter_fndef_key(r.item.as_uuid())
}

/// The function a symbol drawn for a piece of what `what` is (a starter function's key) names: the starter's, so that
/// the piece's Symbol cell offers it (doc 07 §5.6). `None` for a function the starter has not.
pub fn piece_function(what: &str) -> Option<LibRef> {
    crate::output::starter_fndef_by_key(what).map(|def| crate::part_new::copy_ref(def, None))
}

impl crate::Session {
    /// A new drawing named `name` for piece `row` of a part (Draw a new symbol…, doc 07 §5.6): the piece's function
    /// as the starter gives it, its pins standing on the drawing already on the 4 mm grid (the first leaving up, the
    /// next down, pair by pair side by side), each with the text that writes its name where a page prints it, and
    /// the device tag at the upper left.
    ///
    /// # Errors
    /// What the piece is names no starter function.
    pub fn piece_drawing(
        &self,
        row: &crate::part_pieces::PieceRow,
        name: &str,
    ) -> Result<SymbolDraft, Error> {
        let def = crate::output::starter_fndef_by_key(&row.what)
            .ok_or_else(|| Error::Refused(text!("symbol-function-required")))?;
        let mut draft = SymbolDraft::new("", name)?;
        draft.function_ref = piece_function(&row.what);
        draft.function = def.item.clone();
        let step: i64 = 4_000_000;
        let mut cps = Vec::new();
        let mut slots =
            vec![json!({"kind": "tag", "pos": [-1_000_000, 0], "align": "bottom_right", "visible": true})];
        // A coil's or a contact's cross-reference under the tag, as the standard puts it (doc 07a).
        if matches!(
            def.item.contact_kind,
            schema::ContactKind::No
                | schema::ContactKind::Nc
                | schema::ContactKind::Co
                | schema::ContactKind::Coil
        ) {
            slots.push(json!({"kind": "xref", "pos": [-1_000_000, 6_000_000], "align": "top_right", "visible": true}));
        }
        for (i, pin) in def.item.cps.iter().enumerate() {
            let at = i64::try_from(i).unwrap_or(0);
            let (dir, y) = if at % 2 == 0 {
                (schema::Dir4::Up, 0)
            } else {
                (schema::Dir4::Down, 4 * step)
            };
            let pos = [(at / 2) * 2 * step, y];
            cps.push(
                json!({"idx": at, "fn_cp": pin.idx, "dir": dir, "discipline": pin.discipline, "pos": pos}),
            );
            if let Some((off, rot, align)) = symbol_pin_text_place(&dir) {
                slots.push(
                    json!({"kind": {"cp_designation": at}, "pos": [pos[0] + off.x.0, pos[1] + off.y.0],
                    "rot": rot, "align": align, "visible": true}),
                );
            }
        }
        let mut d = serde_json::to_value(&draft).map_err(input)?;
        d["symbol"]["cps"] = json!(cps);
        d["symbol"]["text_slots"] = json!(slots);
        SymbolDraft::parse(&serde_json::to_vec(&d).map_err(input)?)
    }
}

impl SymbolDraft {
    /// Fork an installed symbol by its library/item address, or by its legacy library key.
    ///
    /// # Errors
    /// The symbol or its function definition is unavailable.
    pub fn from_library(registry: &Registry, source: &str, key: &str) -> Result<Self, Error> {
        let found = registry
            .libraries()
            .iter()
            .flat_map(|l| registry.documents(l.id, schema::Kind::Symbol))
            .find_map(|d| match d {
                LibDocument::Symbol(s)
                    if format!("library:{}:{}", s.library_id, s.item_id) == source
                        || s.item.meta.key.as_ref().is_some_and(|k| k.as_str() == source) =>
                {
                    Some(s)
                }
                _ => None,
            })
            .ok_or_else(|| Error::Refused(text!("symbol-input-object")))?;
        Self::fork(registry, &found, key)
    }
}

/// Atomically export a portable draft to a new file; existing files are never overwritten.
///
/// # Errors
/// Encoding, I/O, or an existing destination. A temporary sibling is removed on failure.
pub fn export(draft: &SymbolDraft, path: &Path) -> Result<(), Error> {
    export_with(&ew_store::OsVfs, draft, path)
}

/// [`export`] through `vfs`: the temporary sibling is synced, moved by [`ew_store::Vfs::rename_noreplace`] (where
/// the file system has no hard links, by [`ew_store::Vfs::rename`] after the name is checked absent again, as the
/// project store does) and the folder synced. An existing destination is `symbol-export-exists`; any failure leaves
/// neither the temporary file nor a file of this call at `path`.
///
/// # Errors
/// As [`export`].
pub fn export_with(vfs: &dyn ew_store::Vfs, draft: &SymbolDraft, path: &Path) -> Result<(), Error> {
    use std::io::ErrorKind;
    let bytes = serde_json::to_vec_pretty(draft).map_err(input)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // mint: the name of a temporary file, gone again before the call returns; no record and no saved file names it.
    let id = Id::<()>::try_new_v7().map_err(input)?;
    let temporary = parent.join(format!(".symbol-{id}.tmp"));
    vfs.create_new(&temporary, &bytes).map_err(input)?;
    // Whether this call put the file at `path`: only that file is ever removed again.
    let mut ours = false;
    let placed = vfs
        .sync(&temporary)
        .and_then(|()| match vfs.rename_noreplace(&temporary, path) {
            Ok(()) => {
                ours = true;
                Ok(())
            }
            Err(e) if e.kind() == ErrorKind::Unsupported => match vfs.stat(path) {
                Ok(_) => Err(ErrorKind::AlreadyExists.into()),
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    // A failed rename moved nothing.
                    vfs.rename(&temporary, path)?;
                    ours = true;
                    Ok(())
                }
                Err(e) => Err(e),
            },
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(e),
            Err(e) => {
                // A move by link and unlink can fail after the link, which only succeeds where nothing was: then the file
                // there is ours.
                ours = vfs.read(path).is_ok_and(|held| held == bytes);
                Err(e)
            }
        });
    let placed = placed.and_then(|()| vfs.sync_dir(parent));
    let _ = vfs.remove_file(&temporary);
    match placed {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(Error::Refused(text!("symbol-export-exists"))),
        Err(e) => {
            // An unsynced name of a file this call placed: it goes too.
            if ours {
                let _ = vfs.remove_file(path);
                let _ = vfs.sync_dir(parent);
            }
            Err(input(e))
        }
    }
}

/// Preview graphics with text shaped identically to page output. Slot contents are illustrative except pin designations;
/// `slot_placeholder` names the other slots by their kind (the tag by a sample of the tag a page would show).
pub fn preview_display_list(
    draft: &SymbolDraft,
    geometry: &SymbolGeometry,
    styles: &TextStyleTable,
    slot_placeholder: &dyn Fn(&schema::SlotKind) -> String,
) -> ew_dl::DisplayList {
    preview_display_list_for_pins(draft, geometry, styles, slot_placeholder, None)
}

/// [`preview_display_list`] with optional per-pin designation overrides (used by `Drawing::Piece` so the symbol editor
/// previews the piece row's actual pin names without mutating `draft.function`).
pub fn preview_display_list_for_pins(
    draft: &SymbolDraft,
    geometry: &SymbolGeometry,
    styles: &TextStyleTable,
    slot_placeholder: &dyn Fn(&schema::SlotKind) -> String,
    pin_names: Option<&[String]>,
) -> ew_dl::DisplayList {
    let mut list = geometry.graphics.clone();
    let terminal = schema::draws_terminal(&draft.symbol, &draft.function);
    for text in &geometry.texts {
        let content = match &text.source {
            TextSource::Static(t) => match t.view() {
                MlTextView::Neutral(t) => t.to_owned(),
                MlTextView::Langs(map) => map
                    .iter()
                    .find(|(k, _)| k.as_str() == "en")
                    .or_else(|| map.iter().next())
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default(),
            },
            TextSource::Slot(schema::SlotKind::CpDesignation(idx)) => draft
                .symbol
                .cps
                .iter()
                .find(|c| c.idx == *idx)
                .and_then(|c| {
                    let pos = draft.function.cps.iter().position(|p| p.idx == c.fn_cp);
                    pos.and_then(|i| pin_names.and_then(|names| names.get(i)))
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .or_else(|| {
                            draft
                                .function
                                .cps
                                .iter()
                                .find(|p| p.idx == c.fn_cp)
                                .map(|p| p.designation.to_string())
                        })
                })
                .unwrap_or_default(),
            TextSource::Slot(kind) => slot_placeholder(kind),
        };
        let style_key = match (&text.style_key, &text.source) {
            (Some(key), _) => key.as_str(),
            (None, TextSource::Slot(kind)) => ew_scene::symbol::default_style_key(terminal, kind),
            (None, TextSource::Static(_)) => ew_scene::symbol::DEFAULT_TEXT_STYLE,
        };
        list.items.extend(
            ew_scene::page::symbol_preview_text(text, style_key, &content, ew_text::bundled(), styles)
                .list
                .items,
        );
    }
    list
}

impl SymbolDraft {
    /// A new native-grid draft with a private, empty black-box function definition. An empty key is allowed: the
    /// draft then cannot be published until it has one.
    ///
    /// # Errors
    /// Invalid text in the supplied name or key.
    pub fn new(key: &str, name: &str) -> Result<Self, Error> {
        // Typed in the window: composed, as the draft's file stores it (FT-2543).
        let (key, name) = (&*ew_mltext::to_nfc(key), &*ew_mltext::to_nfc(name));
        let reference = reference(DRAFT_LIBRARY, &format!("{key}.function"), "1.0.0");
        let mut meta = json!({"licence": "CC-BY-SA-4.0", "sources": ["original"], "status": "draft"});
        if !key.is_empty() {
            meta["key"] = json!(key);
        }
        serde_json::from_value(json!({
            "format": FORMAT, "key": key, "version": "1.0.0",
            "symbol": {
                "meta": meta,
                "name": {"en": name}, "grid": {"num": 4000000, "den": 1},
                "fndef": reference, "anchor": "graphic_centre"
            },
            "function": {"category": ["Assembly", "BlackBox", "Generic"], "contact_kind": "black_box"}
        }))
        .map_err(input)
    }

    /// Read authoring JSON. Strict JSON parsing rejects duplicate members before typed loading.
    ///
    /// # Errors
    /// Size, depth, malformed JSON, unsupported envelope version, or invalid format values.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err(Error::Limit {
                what: ew_interop_api::LimitWhat::InputSize,
                max: MAX_BYTES,
            });
        }
        // Bytes that are no text (an archive, say) are no authoring document: refused in words, not by the decoder.
        let text = std::str::from_utf8(bytes).map_err(|_| Error::Refused(text!("symbol-input-object")))?;
        let value = ew_schema::parse_value(text).map_err(Error::Schema)?;
        let mut draft = match Self::deserialize(&value) {
            Ok(draft) => draft,
            Err(e) => {
                // Read again from the bytes only to word the refusal: the reader then gives the place (line and
                // column) that a read of the parsed value cannot.
                let e = serde_json::from_slice::<Self>(bytes).err().unwrap_or(e);
                return Err(
                    typed_refusal(&value).unwrap_or_else(|| Error::Refused(crate::serde_error_text(&e)))
                );
            }
        };
        if draft.format != FORMAT {
            return Err(Error::Refused(text!("symbol-input-version")));
        }
        if draft.symbol.graphics.len() > MAX_ITEMS
            || draft.symbol.cps.len() > MAX_ITEMS
            || draft.function.cps.len() > MAX_ITEMS
        {
            return Err(too_many_items());
        }
        draft.symbol.graphics.iter_mut().for_each(read_closed);
        Ok(draft)
    }

    /// All save-blocking issues, in stable field order. This does not modify the draft.
    pub fn validate(&self) -> Vec<Issue> {
        use ew_schema::{AnchorPolicy, Dir4, Primitive, SlotKind};
        use ew_units::Grid;
        let mut out = Vec::new();
        let mut issue = |code, path: String, detail: String| out.push(Issue { code, path, detail });
        if self.format != FORMAT {
            issue("symbol-input-version", "/format".into(), self.format.clone());
        }
        if self.key.is_empty() {
            issue("symbol-key-required", "/key".into(), String::new());
        } else if self.key.len() > 128
            || !self
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            issue("symbol-invalid-key", "/key".into(), self.key.clone());
        }
        if !ew_schema::is_plain_semver(&self.version) {
            issue("symbol-invalid-version", "/version".into(), self.version.clone());
        }
        if self.symbol.name.is_empty() {
            issue("symbol-name-required", "/symbol/name".into(), self.key.clone());
        }
        if self
            .symbol
            .meta
            .licence
            .as_ref()
            .is_none_or(|s| s.trim().is_empty())
            || self.symbol.meta.sources.iter().all(|s| s.trim().is_empty())
        {
            issue(
                "symbol-provenance-required",
                "/symbol/meta".into(),
                self.key.clone(),
            );
        }
        let native = Grid::new(4_000_000, 1).expect("constant grid");
        if self.symbol.grid != native && self.symbol.grid != Grid::QET_10PX {
            issue("symbol-grid-unsupported", "/symbol/grid".into(), self.key.clone());
        }
        if self.symbol.graphics.len() > MAX_ITEMS
            || self.symbol.cps.len() > MAX_ITEMS
            || self.function.cps.len() > MAX_ITEMS
        {
            issue(
                "symbol-items-limit",
                "/symbol".into(),
                ew_l10n::render::count_words(MAX_ITEMS as u64),
            );
        }
        if matches!(self.function.contact_kind, schema::ContactKind::Unknown(_)) {
            issue(
                "symbol-function-semantics",
                "/function/contact_kind".into(),
                self.key.clone(),
            );
        }
        for (i, cp) in self.function.cps.iter().enumerate() {
            if matches!(cp.discipline, schema::Discipline::Unknown(_))
                || matches!(cp.potential_role, Some(schema::PotentialType::Unknown(_)))
                || matches!(cp.side, Some(schema::Side::Unknown(_)))
                || matches!(cp.port_role, Some(schema::FluidPortRole::Unknown(_)))
            {
                issue(
                    "symbol-function-semantics",
                    format!("/function/cps/{i}"),
                    cp.designation.to_string(),
                );
            }
        }
        for (i, cp) in self.symbol.cps.iter().enumerate() {
            if matches!(cp.discipline, schema::Discipline::Unknown(_)) {
                issue(
                    "symbol-function-semantics",
                    format!("/symbol/cps/{i}"),
                    cp.idx.to_string(),
                );
            }
        }
        // A member this reader does not know is refused before publication, except the importers' extension keys.
        let mut members: Vec<(String, &schema::Extra)> = vec![
            ("/symbol".into(), &self.symbol.extra),
            ("/symbol/meta".into(), &self.symbol.meta.extra),
            ("/function".into(), &self.function.extra),
            ("/function/meta".into(), &self.function.meta.extra),
        ];
        let symbol_cps = self.symbol.cps.iter().map(|c| &c.extra);
        let function_cps = self.function.cps.iter().map(|c| &c.extra);
        members.extend(
            symbol_cps
                .enumerate()
                .map(|(i, e)| (format!("/symbol/cps/{i}"), e)),
        );
        members.extend(
            function_cps
                .enumerate()
                .map(|(i, e)| (format!("/function/cps/{i}"), e)),
        );
        // And of every nested object that publishes with them.
        for (i, p) in self.symbol.graphics.iter().enumerate() {
            let (tag, extra, stroke) = match p {
                Primitive::Line(x) => ("line", &x.extra, x.stroke.as_ref()),
                Primitive::Polyline(x) => ("polyline", &x.extra, x.stroke.as_ref()),
                Primitive::Rect(x) => ("rect", &x.extra, x.stroke.as_ref()),
                Primitive::Circle(x) => ("circle", &x.extra, x.stroke.as_ref()),
                Primitive::Ellipse(x) => ("ellipse", &x.extra, x.stroke.as_ref()),
                Primitive::Arc(x) => ("arc", &x.extra, x.stroke.as_ref()),
                Primitive::Polygon(x) => ("polygon", &x.extra, x.stroke.as_ref()),
                Primitive::Text(x) => ("text", &x.extra, None),
                Primitive::Image(x) => ("image", &x.extra, None),
                _ => continue,
            };
            members.push((format!("/symbol/graphics/{i}/{tag}"), extra));
            if let Some(s) = stroke {
                members.push((format!("/symbol/graphics/{i}/{tag}/stroke"), &s.extra));
            }
        }
        let slots = self.symbol.text_slots.iter().map(|s| &s.extra);
        members.extend(
            slots
                .enumerate()
                .map(|(i, e)| (format!("/symbol/text_slots/{i}"), e)),
        );
        let arrangements = self.symbol.arrangements.iter().map(|a| &a.extra);
        members.extend(
            arrangements
                .enumerate()
                .map(|(i, e)| (format!("/symbol/arrangements/{i}"), e)),
        );
        let links = self.symbol.link_points.iter().map(|l| &l.extra);
        members.extend(
            links
                .enumerate()
                .map(|(i, e)| (format!("/symbol/link_points/{i}"), e)),
        );
        for (i, link) in self.function.internal.iter().enumerate() {
            members.push((format!("/function/internal/{i}"), &link.extra));
            if let schema::InternalKind::PassThrough(spec) = &link.kind {
                members.push((format!("/function/internal/{i}/kind/pass_through"), &spec.extra));
            }
        }
        members.push(("/function/flags".into(), &self.function.flags.extra));
        if let Some(r) = &self.function_ref {
            members.push(("/function_ref".into(), &r.extra));
        }
        // A deprecation's object and its successor's reference in either meta's status.
        for (owner, meta) in [("/symbol", &self.symbol.meta), ("/function", &self.function.meta)] {
            if let schema::ItemStatus::Deprecated(d) = &meta.status {
                members.push((format!("{owner}/meta/status/deprecated"), &d.extra));
                if let Some(s) = &d.successor {
                    members.push((format!("{owner}/meta/status/deprecated/successor"), &s.extra));
                }
            }
        }
        // `ew.note` is a note the shipped content carries for its readers (the black-box frame's): not unknown.
        for (path, extra) in members {
            for name in extra
                .keys()
                .filter(|k| !k.starts_with("qet.") && !matches!(k.as_str(), "source_ref" | "ew.note"))
            {
                let escaped = name.replace('~', "~0").replace('/', "~1");
                issue("symbol-unknown-member", format!("{path}/{escaped}"), name.clone());
            }
        }
        let mut mapped = BTreeSet::new();
        let mut sockets = BTreeSet::new();
        if self.import_notes.iter().any(|n| n.starts_with("eplan-")) && !self.import_reviewed {
            issue(
                "symbol-import-review",
                "/import_reviewed".into(),
                self.key.clone(),
            );
        }
        if self.symbol.graphics.is_empty() {
            issue(
                "symbol-graphics-required",
                "/symbol/graphics".into(),
                self.key.clone(),
            );
        }
        let grid = self.symbol.grid;
        for link in &self.function.internal {
            if link.a == link.b
                || ![link.a, link.b]
                    .iter()
                    .all(|i| self.function.cps.iter().any(|p| p.idx == *i))
                || matches!(link.kind, schema::InternalKind::Unknown(_))
            {
                issue(
                    "symbol-function-connections",
                    "/function/internal".into(),
                    self.key.clone(),
                );
            }
        }
        for (i, cp) in self.symbol.cps.iter().enumerate() {
            let path = format!("/symbol/cps/{i}");
            let function = self.function.cps.iter().find(|p| p.idx == cp.fn_cp);
            let label = function.map_or_else(|| cp.idx.to_string(), |p| p.designation.to_string());
            if grid.at(grid.snap(cp.pos.x)) != Some(cp.pos.x)
                || grid.at(grid.snap(cp.pos.y)) != Some(cp.pos.y)
            {
                issue("symbol-cp-off-grid", format!("{path}/pos"), label.clone());
            }
            // A bus symbol's socket draws pin `fn_cp` of the function that carries its interface (doc 10 §2.7), not a
            // pin of the symbol's own function: one socket per interface and pin.
            let unmapped = match &cp.interface {
                Some(interface) => !sockets.insert((interface.clone(), cp.port_label.clone(), cp.fn_cp)),
                None => {
                    function.is_none_or(|p| !p.physical || p.discipline != cp.discipline)
                        || !mapped.insert(cp.fn_cp)
                }
            };
            if unmapped {
                issue("symbol-cp-mapping", format!("{path}/fn_cp"), label.clone());
            }
            if matches!(cp.dir, Dir4::Unknown(_)) {
                issue("symbol-cp-direction", format!("{path}/dir"), label);
            }
        }
        for (i, slot) in self.symbol.text_slots.iter().enumerate() {
            if matches!(slot.kind, SlotKind::Unknown(_)) {
                issue(
                    "symbol-slot-pin",
                    format!("/symbol/text_slots/{i}/kind"),
                    (i + 1).to_string(),
                );
            }
            if let SlotKind::CpDesignation(idx) = slot.kind
                && !self.symbol.cps.iter().any(|c| c.idx == idx)
            {
                issue(
                    "symbol-slot-pin",
                    format!("/symbol/text_slots/{i}"),
                    idx.to_string(),
                );
            }
        }
        if let AnchorPolicy::Slot(kind) = &self.symbol.anchor
            && !self.symbol.text_slots.iter().any(|s| &s.kind == kind)
        {
            issue("symbol-anchor-slot", "/symbol/anchor".into(), self.key.clone());
        }
        if matches!(self.symbol.anchor, AnchorPolicy::Unknown(_)) {
            issue("symbol-anchor-slot", "/symbol/anchor".into(), self.key.clone());
        }
        let mut names = BTreeSet::new();
        for point in &self.symbol.link_points {
            if !names.insert(point.name.as_str()) {
                issue(
                    "symbol-link-duplicate",
                    "/symbol/link_points".into(),
                    point.name.to_string(),
                );
            }
        }
        // Alternative drawing sets need their own mapping review; never silently publish an unedited variant.
        if !self.symbol.extra_variants.is_empty() {
            issue(
                "symbol-extra-variants",
                "/symbol/extra_variants".into(),
                self.key.clone(),
            );
        }
        for (i, p) in self.symbol.graphics.iter().enumerate() {
            let bad = match p {
                Primitive::Unknown(_) | Primitive::Image(_) => true,
                Primitive::Circle(c) => c.r.0 <= 0,
                Primitive::Rect(p) => {
                    p.rect.0.min().x == p.rect.0.max().x || p.rect.0.min().y == p.rect.0.max().y
                }
                Primitive::Ellipse(p) => {
                    p.rect.0.min().x == p.rect.0.max().x || p.rect.0.min().y == p.rect.0.max().y
                }
                Primitive::Arc(p) => {
                    p.sweep.0 == 0
                        || p.rect.0.min().x == p.rect.0.max().x
                        || p.rect.0.min().y == p.rect.0.max().y
                }
                Primitive::Polyline(p) => p.points.len() < 2,
                Primitive::Polygon(p) => p.points.len() < 3,
                _ => false,
            };
            if bad {
                issue(
                    "symbol-graphic-invalid",
                    format!("/symbol/graphics/{i}"),
                    (i + 1).to_string(),
                );
            }
        }
        // Bound arithmetic before scene lowering; do not traverse arbitrary preserved plugin metadata.
        let geometry = json!({"graphics": self.symbol.graphics, "cps": self.symbol.cps,
            "slots": self.symbol.text_slots, "links": self.symbol.link_points, "anchor": self.symbol.anchor});
        if !bounded(&geometry, 0) {
            issue("symbol-geometry-limit", "/symbol".into(), self.key.clone());
        }
        for arrangement in &self.symbol.arrangements {
            if arrangement
                .slots
                .iter()
                .any(|i| usize::from(*i) >= self.symbol.text_slots.len())
            {
                issue(
                    "symbol-slot-arrangement",
                    "/symbol/arrangements".into(),
                    arrangement.name.to_string(),
                );
            }
        }
        out
    }

    /// The draft drawn for a page of the connection grid `grid` (a symbol placed on a page of another grid): every
    /// length scaled by the ratio of the two grids' steps, every connection point on the grid point of its own
    /// index, so the page's wires meet it; the key gets the grid's suffix (`@qet10` for the QET grid, as the starter
    /// library's QET edition). Strokes keep their pens.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] when the scaled drawing is no symbol (a length out of range).
    pub fn on_grid(&self, grid: units::Grid) -> Result<SymbolDraft, Error> {
        let from = self.symbol.grid;
        let (num, den) = (
            i128::from(grid.num()) * i128::from(from.den()),
            i128::from(grid.den()) * i128::from(from.num()),
        );
        // `v · num / den`, rounded half away from zero.
        let len = |v: &mut Value| {
            if let Some(x) = v.as_i64() {
                let n = i128::from(x) * num;
                let q = (2 * n.abs() + den) / (2 * den);
                *v = json!(i64::try_from(if n < 0 { -q } else { q }).unwrap_or(x));
            }
        };
        let pt = |v: &mut Value| v.as_array_mut().into_iter().flatten().for_each(len);
        let pts = |v: &mut Value| v.as_array_mut().into_iter().flatten().for_each(pt);
        let primitive = |g: &mut Value| {
            let Some((name, body)) = g.as_object_mut().and_then(|o| o.iter_mut().next()) else {
                return;
            };
            type Scaler<'a> = &'a dyn Fn(&mut Value);
            let fields: &[(&str, Scaler<'_>)] = match name.as_str() {
                "line" => &[("from", &pt), ("to", &pt)],
                "polyline" | "polygon" => &[("points", &pts)],
                "rect" => &[("rect", &pts), ("rx", &len), ("ry", &len), ("shadow", &len)],
                "circle" => &[("centre", &pt), ("r", &len)],
                "ellipse" | "arc" | "image" => &[("rect", &pts)],
                "text" => &[("pos", &pt)],
                _ => &[],
            };
            for (field, f) in fields {
                if let Some(v) = body.get_mut(*field) {
                    f(v);
                }
            }
        };
        // A connection point keeps its grid index: it stands where the page's grid has that point.
        let cp = |c: &mut Value| {
            for x in c
                .get_mut("pos")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                let k = from.snap(units::Nm(x.as_i64().unwrap_or(0)));
                *x = json!(grid.at(k).map_or(0, |n| n.0));
            }
        };
        let each = |list: Option<&mut Value>, f: &dyn Fn(&mut Value)| {
            list.and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
                .for_each(f);
        };
        let mut doc = serde_json::to_value(&self.symbol).map_err(|e| Error::Input(e.to_string()))?;
        each(doc.get_mut("graphics"), &primitive);
        each(doc.get_mut("cps"), &cp);
        each(doc.get_mut("text_slots"), &|s: &mut Value| {
            s.get_mut("pos").map(pt);
            s.get_mut("max_width").map(len);
        });
        each(doc.get_mut("link_points"), &|p: &mut Value| {
            p.get_mut("pos").map(pt);
        });
        each(doc.get_mut("extra_variants"), &|v: &mut Value| {
            each(v.get_mut("graphics"), &primitive);
            each(v.get_mut("cps"), &cp);
        });
        if let Some(named) = doc.get_mut("anchor").and_then(|a| a.get_mut("named")) {
            pt(named);
        }
        doc["grid"] = json!(grid);
        let mut out = self.clone();
        out.symbol = serde_json::from_value(doc).map_err(|e| Error::Refused(crate::serde_error_text(&e)))?;
        let suffix = if grid == units::Grid::QET_10PX {
            ew_schema::starter::QET10_EDITION.to_owned()
        } else {
            format!("@grid-{}-{}", grid.num(), grid.den())
        };
        out.key = format!("{}{suffix}", self.key);
        Ok(out)
    }

    /// Preview uses exactly the placement renderer's variant transforms. Refuses unsafe bounds.
    ///
    /// # Errors
    /// Out-of-bounds geometry cannot be lowered safely.
    pub fn preview(&self, variant: u8) -> Result<SymbolGeometry, Error> {
        if self
            .validate()
            .iter()
            .any(|i| matches!(i.code, "symbol-geometry-limit" | "symbol-items-limit"))
        {
            return Err(Error::Refused(text!("symbol-geometry-limit")));
        }
        let orientations = [
            units::Orient2::R0,
            units::Orient2::R90,
            units::Orient2::R180,
            units::Orient2::R270,
            units::Orient2::M0,
            units::Orient2::M90,
            units::Orient2::M180,
            units::Orient2::M270,
        ];
        Ok(lower(&self.symbol, orientations[usize::from(variant % 8)]))
    }

    /// Materialise ordinary symbol/FnDef copies for a target library, without writing anything. A draft without an
    /// identity gets new item IDs from `ids` on every call.
    ///
    /// # Errors
    /// Any save-blocking validation issue.
    pub fn documents(
        &self,
        library: Uuid,
        ids: &mut (dyn IdSource + Send),
    ) -> Result<Vec<LibDocument>, Error> {
        self.materialise(library, &self.publication_identity(ids)?, &self.version)
    }

    /// This draft's identity, with a new UUIDv7 from `ids` for each item it publishes that has none yet.
    fn publication_identity(&self, ids: &mut (dyn IdSource + Send)) -> Result<DraftIdentity, Error> {
        let mut identity = match &self.identity {
            Some(identity) => identity.clone(),
            None => DraftIdentity {
                symbol: mint(ids)?,
                fndef: None,
            },
        };
        if self.function_ref.is_none() && identity.fndef.is_none() {
            identity.fndef = Some(mint(ids)?);
        }
        Ok(identity)
    }

    fn materialise(
        &self,
        library: Uuid,
        identity: &DraftIdentity,
        function_version: &str,
    ) -> Result<Vec<LibDocument>, Error> {
        let issues = self.validate();
        if !issues.is_empty() {
            return Err(Error::Invalid(issues));
        }
        let mut symbol = self.symbol.clone();
        symbol.meta.key = Some(self.key.parse().map_err(input)?);
        let mut docs = Vec::new();
        symbol.fndef = match (&self.function_ref, identity.fndef) {
            (Some(r), _) => r.clone(),
            (None, item) => {
                let item = item
                    .ok_or_else(|| Error::Refused(text!("symbol-function-required")))?
                    .as_uuid();
                let key = format!("{}.function", self.key);
                let mut function = self.function.clone();
                function.meta = symbol.meta.clone();
                function.meta.key = Some(key.parse().map_err(input)?);
                docs.push(copy("fndef", library, item, function_version, &function)?);
                LibRef {
                    library: Id::from_uuid(library),
                    item: Id::from_uuid(item),
                    version_req: format!("={function_version}"),
                    extra: Default::default(),
                }
            }
        };
        let item = identity.symbol.as_uuid();
        docs.push(copy("symbol", library, item, &self.version, &symbol)?);
        Ok(docs)
    }

    /// Publish through the library's existing lock and generation transaction. The first publication mints the
    /// draft's identity and keeps it in the draft. A key the library holds for another item is refused; the owned
    /// function definition keeps the version the library holds while its content is unchanged. An item of
    /// the identity that the library holds under another key is not renamed: the draft publishes a new item with a
    /// new identity, which it takes, and the report names it as added. A new identity's IDs come from `ids`, the
    /// source of new IDs of the session it is saved in ([`crate::Session::ids`]).
    ///
    /// # Errors
    /// Validation, unresolved assigned function, stale function, a key of another item, or the writer's
    /// lock/version/I/O errors. The draft and the library are then unchanged.
    pub fn publish(
        &mut self,
        registry: &mut Registry,
        library: Uuid,
        ids: &mut (dyn IdSource + Send),
    ) -> Result<WriteReport, Error> {
        self.check_function(registry)?;
        let mut identity = self.publication_identity(ids)?;
        let function_key = format!("{}.function", self.key);
        let held = registry.documents(library, schema::Kind::Symbol);
        let held: Vec<_> = held
            .into_iter()
            .chain(registry.documents(library, schema::Kind::Fndef))
            .collect();
        // Whether the library holds `item` under a key other than `key`.
        let elsewhere = |item: Uuid, key: &str| {
            held.iter().any(|d| match d {
                LibDocument::Symbol(s) => s.item_id.as_uuid() == item && !own_key(&s.item.meta, key),
                LibDocument::Fndef(f) => f.item_id.as_uuid() == item && !own_key(&f.item.meta, key),
                _ => false,
            })
        };
        if elsewhere(identity.symbol.as_uuid(), &self.key) {
            identity = DraftIdentity {
                symbol: mint(ids)?,
                fndef: None,
            };
        }
        if identity
            .fndef
            .is_some_and(|f| elsewhere(f.as_uuid(), &function_key))
        {
            identity.fndef = None;
        }
        if self.function_ref.is_none() && identity.fndef.is_none() {
            identity.fndef = Some(mint(ids)?);
        }
        let mut docs = self.materialise(library, &identity, &self.version)?;
        let owned = identity.fndef.filter(|_| self.function_ref.is_none());
        let mut held_function = None;
        for doc in held {
            let (item, key, function, ours) = match &doc {
                LibDocument::Symbol(s) => (
                    s.item_id,
                    &s.item.meta.key,
                    false,
                    Some(identity.symbol.as_uuid()),
                ),
                LibDocument::Fndef(f) => (f.item_id, &f.item.meta.key, true, owned.map(|i| i.as_uuid())),
                _ => continue,
            };
            let wanted = if function { &function_key } else { &self.key };
            let same_key = key.as_ref().is_some_and(|k| k.as_str() == wanted);
            if ours.is_some() && Some(item.as_uuid()) != ours && same_key {
                return Err(Error::KeyTaken {
                    key: wanted.clone(),
                    function,
                });
            }
            if let LibDocument::Fndef(f) = doc
                && Some(item.as_uuid()) == ours
            {
                held_function = Some(f);
            }
        }
        let new_function = docs.iter().find_map(|d| match d {
            LibDocument::Fndef(f) => Some(&f.item),
            _ => None,
        });
        if let Some(held) =
            held_function.filter(|h| Some(&h.item) == new_function && h.version != self.version)
        {
            docs = self.materialise(library, &identity, &held.version)?;
        }
        let report = registry.write(library, &docs).map_err(Error::Library)?;
        self.identity = Some(identity);
        Ok(report)
    }

    /// Whether it draws a terminal, which goes on a strip.
    pub fn is_terminal(&self) -> bool {
        ew_rds::category_flags(self.function.category.0.as_str()).terminal
    }

    /// Verify an assigned function before publishing or placing the draft.
    ///
    /// # Errors
    /// The function is unavailable or the portable snapshot differs from the referenced definition.
    pub fn check_function(&self, registry: &Registry) -> Result<(), Error> {
        if let Some(r) = &self.function_ref {
            match registry.resolve(r).map_err(Error::Library)? {
                LibDocument::Fndef(f) if f.item == self.function => {}
                _ => return Err(Error::Refused(text!("symbol-function-changed"))),
            }
        }
        Ok(())
    }

    /// Fork a library symbol and its function into a portable, independent draft.
    ///
    /// # Errors
    /// Missing function definition or invalid new key.
    pub fn fork(registry: &Registry, symbol: &LibCopy<SymbolDef>, key: &str) -> Result<Self, Error> {
        let LibDocument::Fndef(function) = registry.resolve(&symbol.item.fndef).map_err(Error::Library)?
        else {
            return Err(Error::Refused(text!("symbol-function-required")));
        };
        let mut draft = Self::new(key, key)?;
        draft.identity = kept_identity(symbol, &function, key);
        // The same item keeps the version its library holds, which Save steps from; a new item starts at the first.
        if draft.identity.is_some() {
            draft.version.clone_from(&symbol.version);
        }
        draft.symbol = symbol.item.clone();
        draft.function = function.item;
        draft.symbol.meta.key = Some(key.parse().map_err(input)?);
        Ok(draft)
    }
}

/// The identity a draft keeps from the symbol it comes from: only under the symbol's own key, and its function
/// definition's only when that is the symbol's own one. Another key makes a new item.
fn kept_identity(symbol: &LibCopy<SymbolDef>, function: &LibCopy<FnDef>, key: &str) -> Option<DraftIdentity> {
    let own = |k: Option<&ew_mltext::Ident>, expected: &str| k.is_some_and(|k| k.as_str() == expected);
    own(symbol.item.meta.key.as_ref(), key).then(|| DraftIdentity {
        symbol: Id::from_uuid(symbol.item_id.as_uuid()),
        fndef: (function.library_id == symbol.library_id
            && own(function.item.meta.key.as_ref(), &format!("{key}.function")))
        .then(|| Id::from_uuid(function.item_id.as_uuid())),
    })
}

/// A new item ID from `ids`.
fn mint<T>(ids: &mut (dyn IdSource + Send)) -> Result<Id<T>, Error> {
    ew_ids::V7Generator::new(crate::new_project::ByRef(ids))
        .try_next()
        .map_err(input)
}

/// Whether an item's metadata names it `key`.
fn own_key(meta: &schema::ItemMeta, key: &str) -> bool {
    meta.key.as_ref().is_some_and(|k| k.as_str() == key)
}

fn bounded(v: &Value, depth: usize) -> bool {
    if depth > 64 {
        return false;
    }
    match v {
        Value::Number(n) => n.as_i64().is_some_and(|n| n.unsigned_abs() <= 1_000_000_000_000),
        Value::Array(a) => a.len() <= MAX_ITEMS && a.iter().all(|v| bounded(v, depth + 1)),
        Value::Object(o) => o.len() <= MAX_ITEMS && o.values().all(|v| bounded(v, depth + 1)),
        Value::String(s) => s.len() <= 65_536,
        _ => true,
    }
}

fn reference(library: Uuid, key: &str, version: &str) -> LibRef {
    LibRef {
        library: Id::from_uuid(library),
        item: v5::imported_id(library, key),
        version_req: format!("={version}"),
        extra: Default::default(),
    }
}

fn copy<T: Serialize>(
    kind: &str,
    library: Uuid,
    item_id: Uuid,
    version: &str,
    item: &T,
) -> Result<LibDocument, Error> {
    let mut value = serde_json::to_value(item).map_err(input)?;
    let map = value
        .as_object_mut()
        .ok_or_else(|| Error::Refused(text!("symbol-input-object")))?;
    map.extend(
        json!({"$k": kind, "id": v5::lib_copy_id::<()>(library, item_id),
        "library_id": library, "item_id": item_id, "version": version,
        "sha256": format!("sha256:{}", "0".repeat(64))})
        .as_object()
        .expect("object")
        .clone(),
    );
    let (mut doc, malformed) = LibDocument::load(value).map_err(input)?;
    if !malformed.is_empty() {
        return Err(Error::Refused(text!("symbol-input-object")));
    }
    let hash =
        ew_format::library_copy_hash(&doc).ok_or_else(|| Error::Refused(text!("symbol-input-object")))?;
    match &mut doc {
        LibDocument::Symbol(s) => s.sha256 = Sha256(hash),
        LibDocument::Fndef(f) => f.sha256 = Sha256(hash),
        _ => return Err(Error::Refused(text!("symbol-input-object"))),
    }
    Ok(doc)
}

/// Read only a regular file, with a bound enforced while reading as well as before it.
///
/// # Errors
/// A link, device, oversized input, or I/O failure.
pub fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    read_bounded_file(path, MAX_BYTES)
}

fn read_bounded_file(path: &Path, limit: u64) -> Result<Vec<u8>, Error> {
    let meta = std::fs::symlink_metadata(path).map_err(input)?;
    if !meta.file_type().is_file() {
        return Err(Error::Refused(text!("symbol-input-object")));
    }
    if meta.len() > limit {
        return Err(Error::Limit {
            what: ew_interop_api::LimitWhat::InputSize,
            max: limit,
        });
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(input)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(input)?;
    if bytes.len() as u64 > limit {
        return Err(Error::Limit {
            what: ew_interop_api::LimitWhat::InputSize,
            max: limit,
        });
    }
    Ok(bytes)
}

/// JSON Schema for the authoring envelope, using the released types.
pub fn json_schema() -> Value {
    let mut schema = serde_json::to_value(schemars::schema_for!(SymbolDraft)).expect("schema serialises");
    schema["properties"]["format"]["const"] = json!(FORMAT);
    schema["properties"]["key"]["pattern"] = json!("^[A-Za-z0-9._-]{1,128}$");
    schema["properties"]["version"]["pattern"] =
        json!("^(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$");
    schema
}

/// Import a QElectroTech element as an independent editable draft, preserving its grid and provenance.
///
/// # Errors
/// Invalid or oversized XML, or an unresolved built-in function.
pub fn import_qet(bytes: &[u8], name: &str, key: &str) -> Result<SymbolDraft, Error> {
    front_door(name, &[bytes.len() as u64], || {
        qet(bytes, name, key).map(|d| vec![d])
    })?
    .pop()
    .ok_or_else(|| Error::Refused(text!("symbol-input-object")))
}

fn qet(bytes: &[u8], name: &str, key: &str) -> Result<SymbolDraft, Error> {
    use ew_interop_api::{Limits, LineageInfo};
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Error::Limit {
            what: ew_interop_api::LimitWhat::InputSize,
            max: MAX_BYTES,
        });
    }
    let xml = std::str::from_utf8(bytes).map_err(input)?;
    let source = ew_import_qet::ElementSource::new(name, None).map_err(input)?;
    let lineage = LineageInfo {
        id: Id::from_uuid(DRAFT_LIBRARY),
        namespace: DRAFT_LIBRARY,
    };
    let imported = ew_import_qet::read_element(
        xml,
        &source,
        &lineage,
        Id::from_uuid(DRAFT_LIBRARY),
        &Limits::element_definition(),
        &crate::output::starter_function,
    )
    .map_err(refused)?;
    let function = match imported.fndef {
        Some(f) => f.item,
        None => match Registry::starter_only()
            .resolve(&imported.symbol.item.fndef)
            .map_err(Error::Library)?
        {
            LibDocument::Fndef(f) => f.item,
            _ => return Err(Error::Refused(text!("symbol-function-required"))),
        },
    };
    let mut draft = SymbolDraft::new(key, key)?;
    draft.symbol = imported.symbol.item;
    draft.function = function;
    if !imported.entries.is_empty() {
        draft.import_notes.push("symbol-qet-review".into());
    }
    draft.import_details = imported
        .entries
        .into_iter()
        .map(|entry| {
            let (kind, args) = entry.say.stored();
            ImportDetail {
                code: entry.code.to_string(),
                message: String::new(),
                kind: Some(kind),
                args,
                line: entry.location.and_then(|location| location.line),
            }
        })
        .collect();
    draft.symbol.meta.key = Some(key.parse().map_err(input)?);
    Ok(draft)
}

/// The key of a symbol imported from `path` without one (no shared default key): the file's name before its
/// first dot (the whole name when that is empty), each character other than an ASCII letter, a digit, `_` or `-`
/// replaced by `_`.
pub fn file_key(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let stem = name.split('.').next().filter(|s| !s.is_empty()).unwrap_or(&name);
    stem.chars()
        .take(100)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Open portable JSON, a QElectroTech element, or EPLAN input. Archive candidates stay separate.
///
/// # Errors
/// Unsupported input, parsing, resource limits or unsafe file type.
pub fn open(path: &Path, key: &str) -> Result<Vec<SymbolDraft>, Error> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "slk" {
        use sha2::{Digest, Sha256};
        let descriptor = read_bounded_file(path, 8192)?;
        let directory = ew_import_eplan::slk::directory(&descriptor).map_err(eplan_refusal)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(input)?;
        // NFR-SEC-18: the `.sdb` folder and its tables are read as themselves, never through a
        // link, whatever it points to.
        let link = |p: &Path| {
            std::fs::symlink_metadata(p)
                .map(|m| m.file_type().is_symlink())
                .map_err(|_| Error::Refused(text!("eplan-slk-companion")))
        };
        let folder = parent.join(&directory);
        let linked = || Error::Refused(text!("eplan-slk-link", directory.clone()));
        if link(&folder)? {
            return Err(linked());
        }
        let root = folder
            .canonicalize()
            .map_err(|_| Error::Refused(text!("eplan-slk-companion")))?;
        if root.parent() != Some(parent.as_path()) {
            return Err(linked());
        }
        let mut files = std::collections::BTreeMap::new();
        let mut hash = Sha256::new();
        hash.update(&descriptor);
        let mut total = 0u64;
        let mut sizes = vec![descriptor.len() as u64];
        for name in ew_import_eplan::slk::FILES {
            let file = root.join(name);
            if link(&file)?
                || file
                    .canonicalize()
                    .map_err(|_| Error::Refused(text!("eplan-slk-companion")))?
                    .parent()
                    != Some(root.as_path())
            {
                return Err(Error::Refused(text!(
                    "eplan-slk-link",
                    format!("{directory}/{name}")
                )));
            }
            let bytes = read_bounded_file(&file, ew_import_eplan::MAX_FILE)?;
            total += bytes.len() as u64;
            if total > ew_import_eplan::MAX_TOTAL {
                return Err(refused(ew_interop_api::ImportError::limit(
                    ew_interop_api::LimitWhat::CollectionSize,
                    ew_import_eplan::MAX_TOTAL,
                )));
            }
            hash.update(name.as_bytes());
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(&bytes);
            sizes.push(bytes.len() as u64);
            files.insert(name.to_owned(), bytes);
        }
        let name = path.file_name().and_then(|e| e.to_str()).unwrap_or("symbol");
        let hash = format!("{:x}", hash.finalize());
        return front_door(name, &sizes, || {
            eplan_drafts(
                ew_import_eplan::slk::read(&files).map_err(eplan_refusal)?,
                key,
                &hash,
            )
        });
    }
    let eplan = matches!(
        ext.as_str(),
        "edz" | "zip" | "7z" | "pxf" | "ema" | "ems" | "esl" | "slk" | "xml"
    );
    let bytes = read_bounded_file(
        path,
        if eplan {
            ew_import_eplan::MAX_INPUT
        } else if ext == "dxf" {
            crate::import::Limits::element_definition().max_input_bytes
        } else {
            MAX_BYTES
        },
    )?;
    let name = path.file_name().and_then(|e| e.to_str()).unwrap_or("symbol");
    if eplan {
        import_eplan(&bytes, name, key)
    } else if ext == "elmt" {
        Ok(vec![import_qet(&bytes, name, key)?])
    } else if ext == "dxf" {
        // A drawing without a unit is read in millimetres here, with EW-IMP-251 among its details.
        import_dxf(&bytes, name, key, Some(ew_import_dxf::Unit::Millimetre))
    } else {
        front_door(name, &[bytes.len() as u64], || {
            Ok(vec![SymbolDraft::parse(&bytes)?])
        })
    }
}

/// EPLAN input becomes reviewable drafts. Unresolved macro connections have an unknown direction,
/// so they cannot masquerade as verified electrical connection points.
///
/// # Errors
/// Any importer refusal or a recovered object outside the native format.
pub fn import_eplan(bytes: &[u8], name: &str, key: &str) -> Result<Vec<SymbolDraft>, Error> {
    use sha2::{Digest, Sha256};
    front_door(name, &[bytes.len() as u64], || {
        let hash = format!("{:x}", Sha256::digest(bytes));
        eplan_drafts(
            ew_import_eplan::read(bytes, name).map_err(eplan_refusal)?,
            key,
            &hash,
        )
    })
}

/// The DXF→symbol wizard (doc 14 §6.2, FR-IMP-034): one reviewable draft per named block of the drawing (read in
/// `unit` when its header names none), with the importer's steps 1 to 7 done: the drawing in the symbol frame, the tag
/// and function-text slots, the connection points on the native grid with their directions, and its findings
/// (EW-IMP-256 for a snapped point) as import details. Step 8: the draft carries the file's hash as its source and
/// foreign terms without a licence, which the author supplies before publishing into a user library.
///
/// # Errors
///
/// The importer's refusal in words (no DXF, a limit, a missing unit), or no block to make a symbol of.
pub fn import_dxf(
    bytes: &[u8],
    name: &str,
    key: &str,
    unit: Option<ew_import_dxf::Unit>,
) -> Result<Vec<SymbolDraft>, Error> {
    use ew_interop_api::Limits;
    use sha2::{Digest, Sha256};
    let limits = Limits::default();
    front_door(name, &[bytes.len() as u64], || {
        let blocks =
            ew_import_dxf::symbols(bytes, &limits, unit, ew_units::Grid::MM4, name).map_err(|e| {
                if ew_import_dxf::is_no_unit(&e) {
                    Error::Refused(text!("dxf-no-unit"))
                } else {
                    // The reader's refusal as it says it: the file's fault, a limit and its number.
                    Error::Refused(ew_checks::rules::imp::refusal_text(&e))
                }
            })?;
        if blocks.is_empty() {
            return Err(Error::Refused(text!("dxf-no-blocks")));
        }
        let hash = format!("{:x}", Sha256::digest(bytes));
        blocks
            .into_iter()
            .enumerate()
            .map(|(i, b)| {
                let mut d = serde_json::to_value(SymbolDraft::new(&format!("{key}.{}", i + 1), &b.name)?).map_err(input)?;
                d["symbol"]["graphics"] = json!(b.graphics);
                // No licence is inferred from a vendor drawing; the author supplies the terms before publication.
                d["symbol"]["meta"]["licence"] = json!("");
                d["symbol"]["meta"]["foreign_terms"] = json!(true);
                d["symbol"]["meta"]["sources"] = json!([format!("dxf:sha256:{hash}")]);
                d["symbol"]["cps"] = json!(b.pins.iter().enumerate().map(|(n, p)| json!({"idx": n + 1, "fn_cp": n + 1, "pos": p.pos, "dir": p.dir})).collect::<Vec<_>>());
                d["function"]["cps"] = json!(b.pins.iter().enumerate().map(|(n, p)| json!({"idx": n + 1, "designation": p.designation})).collect::<Vec<_>>());
                let slot = |kind: &str, s: &ew_import_dxf::SymbolSlot| json!({"kind": kind, "pos": s.pos, "rot": s.angle, "align": "middle_left", "visible": true});
                let slots: Vec<Value> = [("tag", &b.tag), ("function_text", &b.function_text)]
                    .into_iter()
                    .filter_map(|(kind, s)| s.as_ref().map(|s| slot(kind, s)))
                    .collect();
                if !slots.is_empty() {
                    d["symbol"]["text_slots"] = json!(slots);
                }
                d["import_details"] = json!(b
                    .entries
                    .iter()
                    .map(|e| {
                        let (kind, args) = e.say.stored();
                        json!({"code": e.code.to_string(), "kind": kind, "args": args, "line": null})
                    })
                    .collect::<Vec<_>>());
                SymbolDraft::parse(&serde_json::to_vec(&d).map_err(input)?)
            })
            .collect()
    })
}

fn eplan_drafts(
    imported: Vec<ew_import_eplan::ImportedSymbol>,
    key: &str,
    hash: &str,
) -> Result<Vec<SymbolDraft>, Error> {
    imported.into_iter().enumerate().map(|(i, imported)| {
        let mut d = serde_json::to_value(SymbolDraft::new(&format!("{key}.{}", i+1), &imported.name)?).map_err(input)?;
        d["symbol"]["graphics"] = json!(imported.graphics);
        // No licence grant is inferred from a download. The author supplies the actual terms before publication.
        d["symbol"]["meta"]["licence"] = json!("");
        d["symbol"]["meta"]["foreign_terms"] = json!(true);
        d["symbol"]["meta"]["sources"] = json!([format!("eplan:sha256:{hash}")]);
        d["symbol"]["cps"] = json!(imported.pins.iter().enumerate().map(|(n,p)| json!({"idx":n+1,"fn_cp":n+1,"pos":p.position,"dir":p.direction.as_deref().unwrap_or("unassigned")})).collect::<Vec<_>>());
        d["function"]["cps"] = json!(imported.pins.iter().enumerate().map(|(n,p)| json!({"idx":n+1,"designation":p.designation})).collect::<Vec<_>>());
        d["import_notes"] = json!(imported.notes);
        SymbolDraft::parse(&serde_json::to_vec(&d).map_err(input)?)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic inside a symbol import is the front door's refusal, in words; an input over the limit is refused by the
    /// limit it is over, named (it said "the supported size or complexity").
    #[test]
    fn a_panic_in_a_symbol_import_is_refused_in_words() {
        let e = front_door("x.edz", &[1], || panic!("decoder fault")).unwrap_err();
        assert_eq!(
            e.to_string(),
            "The importer stopped on an internal error while reading x.edz; nothing was imported."
        );
        let e = front_door("x.edz", &[17 * 1024 * 1024], || Ok(Vec::new())).unwrap_err();
        assert!(
            e.to_string()
                .starts_with("input exceeds the input size limit of "),
            "{e}"
        );
    }
}
