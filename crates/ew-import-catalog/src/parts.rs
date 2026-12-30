// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! [`parse_parts`]: a mapped parts table into part documents, the new manufacturers they name, and the row report
//! (FR-PRT-016).

use std::collections::BTreeMap;

use ew_interop_api::ew_ids::v5::{self, LineageAnchor};
use ew_interop_api::ew_ids::{Id, Uuid};
use ew_interop_api::ew_mltext::Ident;
use ew_interop_api::ew_schema::{
    Cause, Date, LibCopy, LibDocument, LibItem, LibRef, Library, Manufacturer, Part, Sha256, Unit,
    normalize_nfc,
};
use ew_interop_api::ew_units::Dec3;
use ew_interop_api::{
    CatalogSay, Code, ImportError, ImportInput, ImportReport, Limits, PartDraft, ReportEntry, Severity,
    SourceFile, SourceInfo, SourceLocation,
};
use ew_interop_api::{pn_norm, pn_search};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::Digest;

use crate::map::{ColumnMap, Member};
use crate::table::{self, Cell, SheetTable, SourceFormat};

/// What a source knows of a part laid over the part the target holds of its maker and number ([`Lay`]).
#[derive(Clone, PartialEq, Debug)]
pub struct Over {
    /// The part as the target will hold it.
    pub part: Part,
    /// What became of the held part's pieces and pins.
    pub laid: Vec<ew_interop_api::Say>,
    /// What stays as a person made it where the source says otherwise, which the report says of the row (EW-IMP-211).
    pub stays: Vec<ew_interop_api::Say>,
}

/// How a source's part is laid over the part the target holds of its maker and number (`None`: the target holds none),
/// which the host says: every part a [`Placer`] places goes through it, so that no part stands in a held one's place by
/// default.
pub type Lay<'a> = dyn Fn(Option<&LibCopy<Part>>, &Part) -> Over + 'a;

/// The importer's ID: the `ImportLineage.importer` of its namespace and the report's importer.
pub const IMPORTER_ID: &str = "catalog";

/// The importer's version, recorded in the report; bumped on every mapping change.
pub const IMPORTER_VERSION: &str = "1";

/// The version of a part or manufacturer the target does not hold yet.
pub const FIRST_VERSION: &str = "1.0.0";

/// The namespace of the item IDs a parts import mints for library `library` (ADR-0004 amendment 4): the lineage of
/// importer [`IMPORTER_ID`] anchored on the library ID, so a re-import of a list updates its items in place.
pub fn namespace(library: Uuid) -> Uuid {
    v5::lineage_namespace(
        IMPORTER_ID,
        &LineageAnchor::Fixed(&library.hyphenated().to_string()),
    )
    .unwrap_or_else(|_| unreachable!("the importer ID is a valid lineage name"))
}

/// The item ID of the part `pn_norm` of manufacturer `key` in library `library`:
/// `v5(namespace(library), "parts|<key>|<pn_norm>")`.
pub fn part_item(library: Uuid, key: &str, pn_norm: &str) -> Uuid {
    v5::imported_id::<()>(namespace(library), &format!("parts|{key}|{pn_norm}")).as_uuid()
}

/// The item ID of a manufacturer the import creates in library `library`: `v5(namespace(library),
/// "manufacturers|<key>")`.
pub fn manufacturer_item(library: Uuid, key: &str) -> Uuid {
    v5::imported_id::<()>(namespace(library), &format!("manufacturers|{key}")).as_uuid()
}

fn no_existing(_: Uuid) -> Option<LibCopy<Part>> {
    None
}

/// Whether `held`, found by an item ID, is another part than the one numbered `number`: 0.5.0 minted an ID from a number
/// without its dots and slashes ([`pn_search`]), so the ID of `TB 25` may be the one it gave `TB 2.5`.
fn another(held: &LibCopy<Part>, number: &str) -> bool {
    let held = held.item.part_number.as_str();
    pn_norm(held) != pn_norm(number) && pn_search(held) == pn_search(number)
}

/// Where the parts go, and what is there already.
pub struct CatalogTarget<'a> {
    /// The library's ID: a writable library, or the project's ID for project-local copies (`parts.import`).
    pub library: Uuid,
    /// The import date, stamped on new and changed parts (`meta.as_of`); a parameter, never the clock (doc 07 §3.6).
    pub as_of: Option<Date>,
    /// Give a changed part the next patch version instead of keeping the held one (`--bump`): a library refuses other
    /// content under a published version (doc 05 §13.1).
    pub bump: bool,
    /// The input limits.
    pub limits: Limits,
    /// The target's current part of an item ID, if it holds one.
    pub existing: &'a dyn Fn(Uuid) -> Option<LibCopy<Part>>,
    /// Give every manufacturer a master record of another library resolves to a copy in the target (a project, whose
    /// parts name embedded manufacturer copies): item [`manufacturer_item`]`(library, key)`, version
    /// [`FIRST_VERSION`], the record's content; the parts name the copy. Without it the parts name the master record.
    pub local_manufacturers: bool,
    /// With [`CatalogTarget::local_manufacturers`], the libraries whose master records the parts name directly
    /// instead of a copy: a library target's manifest `depends`.
    pub shared: &'a [Uuid],
}

impl CatalogTarget<'static> {
    /// A target `library` that holds no part yet, without a date, no bump, the table limits
    /// ([`crate::table_limits`]: cells of at most 32 KiB), the parts naming the master's manufacturer records.
    pub fn new(library: Uuid) -> CatalogTarget<'static> {
        CatalogTarget {
            library,
            as_of: None,
            bump: false,
            limits: crate::table_limits(),
            existing: &no_existing,
            local_manufacturers: false,
            shared: &[],
        }
    }
}

/// What became of one part of a row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowStatus {
    /// A part the target does not hold.
    New,
    /// A part the target holds with other content. `version` is the held one unless the import bumps it; a library
    /// write of an unbumped change is refused ([`RowOutcome::needs_bump`]).
    Updated {
        /// The held version.
        from: String,
        /// The version the part is written with.
        version: String,
    },
    /// A part the target holds with the same content (the import date and source aside); written as held.
    Unchanged,
    /// The row names the same manufacturer and part number as an earlier row, with the same content.
    Duplicate {
        /// The earlier row's line.
        of_line: u32,
    },
    /// The row was not imported, with the reason.
    Rejected(RowRefusal),
}

/// Why a row was not imported. The report says it by [`RowRefusal::say`]; a window says each in its own words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowRefusal {
    /// The row has no part number.
    NoPartNumber,
    /// The row has no manufacturer.
    NoManufacturer,
    /// A mapped column's cell holds a spreadsheet error.
    ErrorCell {
        /// The column's header.
        column: String,
        /// The error the cell holds (`#DIV/0!`).
        error: String,
    },
    /// A value of the row does not read: what the finding says (the column, the cell and why).
    Value(CatalogSay),
    /// The manufacturer names several records of the master list.
    Ambiguous {
        /// The cell's text.
        maker: String,
        /// The keys of the records it names.
        keys: Vec<String>,
    },
    /// The manufacturer has no letters or digits.
    MakerWithoutLetters(String),
    /// The part number has no letters or digits.
    NumberWithoutLetters(String),
    /// The row repeats an earlier row's manufacturer and part number with other content.
    Repeats {
        /// The earlier row's line.
        line: u32,
    },
    /// The held version of the part cannot be bumped.
    NoNextVersion(String),
    /// The host refused the row's part, saying why as a message kind.
    Host(CatalogSay),
}

impl RowRefusal {
    /// What the report says of the rejected row.
    pub fn say(&self) -> CatalogSay {
        match self {
            RowRefusal::NoPartNumber => CatalogSay::RejectNoPartNumber,
            RowRefusal::NoManufacturer => CatalogSay::RejectNoManufacturer,
            RowRefusal::ErrorCell { column, error } => CatalogSay::RejectErrorCell {
                column: ew_interop_api::Datum::from_file(column),
                error: ew_interop_api::Datum::from_file(error),
            },
            RowRefusal::Value(say) => say.clone(),
            RowRefusal::Host(say) => say.clone(),
            RowRefusal::Ambiguous { maker, keys } => CatalogSay::RejectMakerAmbiguous {
                maker: ew_interop_api::Datum::from_file(maker),
                keys: ew_interop_api::Datum::from_file(keys.join(", ")),
            },
            RowRefusal::MakerWithoutLetters(t) => CatalogSay::RejectMakerNoLetters {
                maker: ew_interop_api::Datum::from_file(t),
            },
            RowRefusal::NumberWithoutLetters(t) => CatalogSay::RejectNumberNoLetters {
                number: ew_interop_api::Datum::from_file(t),
            },
            RowRefusal::Repeats { line } => CatalogSay::RejectRepeats { line: (*line).into() },
            RowRefusal::NoNextVersion(v) => CatalogSay::RejectNoNextVersion {
                version: ew_interop_api::Datum::from_file(v),
            },
        }
    }
}

/// One part of a row: a row is one part, or one candidate of an "A / B" part number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowOutcome {
    /// The row's line (CSV) or row number (XLSX).
    pub line: u32,
    /// The part number, as the row has it (one candidate of a split cell).
    pub part_number: String,
    /// The part's item ID, once it is known.
    pub item: Option<Uuid>,
    /// One of the candidates of an "A / B" part number (FR-PRT-004), flagged for review.
    pub candidate: bool,
    /// What became of it.
    pub status: RowStatus,
    /// The filled cells of the row that the host left out of the part ([`Built::left_out`]), as the report says them of
    /// the row; empty for a part of a row the host did not build and for one that is not taken.
    pub left_out: Vec<ew_interop_api::Say>,
    /// What became of the held part's pieces and pins ([`Over::laid`]).
    pub laid: Vec<ew_interop_api::Say>,
    /// What stays of it as a person made it ([`Over::stays`]).
    pub stays: Vec<ew_interop_api::Say>,
}

impl RowOutcome {
    /// Whether the part changed under its held version: a library write refuses it unless the import bumps it.
    pub fn needs_bump(&self) -> bool {
        matches!(&self.status, RowStatus::Updated { from, version } if from == version)
    }
}

/// The counts of a parts import, by status.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RowCounts {
    /// New parts.
    pub new: usize,
    /// Updated parts.
    pub updated: usize,
    /// Unchanged parts.
    pub unchanged: usize,
    /// Duplicate rows.
    pub duplicate: usize,
    /// Rejected rows (or candidates).
    pub rejected: usize,
}

/// The result of [`parse_parts`].
#[derive(Clone, PartialEq, Debug)]
pub struct PartsImport {
    /// The part documents, new, updated and unchanged, in row order.
    pub parts: Vec<LibDocument>,
    /// The manufacturer copies the parts name in the target, by item ID: the manufacturers the import creates (names
    /// no master record matched) and, with [`CatalogTarget::local_manufacturers`], the copies of the master records
    /// the parts resolve to.
    pub manufacturers: Vec<LibDocument>,
    /// One outcome per part of a row (two for an "A / B" part number), in row order; empty rows are skipped.
    pub rows: Vec<RowOutcome>,
    /// The parts a holder may have under the source's own words ([`PartDraft::known_as`]), by item ID: every
    /// manufacturer key and normalised number that is the part, the one it has here first.
    pub forms: BTreeMap<Uuid, Vec<Form>>,
    /// Each part as the source has it, before it was laid over a held one, by item ID: to lay it again where the held
    /// part changed since.
    pub read: BTreeMap<Uuid, Part>,
    /// The document files the source brings that its parts name, for the library to keep (doc 07 §3.6); empty where the
    /// source brings none.
    pub files: Vec<SourceFile>,
    /// The report: unmapped columns, rejected rows, split part numbers, aliases and new manufacturers.
    pub report: ImportReport,
}

/// What a part is known by: its manufacturer's key and its normalised number.
pub type Form = (String, String);

impl PartsImport {
    /// The counts by status.
    pub fn counts(&self) -> RowCounts {
        let mut c = RowCounts::default();
        for r in &self.rows {
            match r.status {
                RowStatus::New => c.new += 1,
                RowStatus::Updated { .. } => c.updated += 1,
                RowStatus::Unchanged => c.unchanged += 1,
                RowStatus::Duplicate { .. } => c.duplicate += 1,
                RowStatus::Rejected(_) => c.rejected += 1,
            }
        }
        c
    }

    /// The rows whose part changed under its held version (see [`RowOutcome::needs_bump`]).
    pub fn needs_bump(&self) -> Vec<&RowOutcome> {
        self.rows.iter().filter(|r| r.needs_bump()).collect()
    }
}

/// The SHA-256 of an item's compact JSON (doc 05 §13.2, EW-CORE-014).
fn item_sha256<T: Serialize>(item: &T) -> Sha256 {
    let json = serde_json::to_string(item).unwrap_or_default();
    Sha256(sha2::Sha256::digest(json.as_bytes()).into())
}

/// A copy of `item` in `library` as the item `item_id` at `version`.
fn copy<T: Serialize>(library: Uuid, item_id: Uuid, version: &str, item: T) -> LibCopy<T> {
    LibCopy {
        id: v5::lib_copy_id(library, item_id),
        v: 1,
        library_id: Id::<Library>::from_uuid(library),
        item_id: Id::<LibItem>::from_uuid(item_id),
        version: version.to_owned(),
        sha256: item_sha256(&item),
        item,
    }
}

/// `^MAJOR` for a version 1 or above, `^0.MINOR` below (the requirement forms of library references).
fn caret(version: &str) -> String {
    let mut parts = version.split('.');
    match (parts.next(), parts.next()) {
        (Some("0"), Some(minor)) => format!("^0.{minor}"),
        (Some(major), _) => format!("^{major}"),
        _ => "*".to_owned(),
    }
}

/// `src` with every text in the composed form (NFC, FT-2543): a source's texts are a person's input, so a part number, a
/// manufacturer or a description whose accent the file writes as a character of its own is placed as the format stores
/// it, never refused for its form. The one door of every parts source (a table's rows, EPLAN's articles).
fn composed(src: &PartDraft) -> PartDraft {
    let mut v = serde_json::json!([
        src.part_number,
        src.manufacturer,
        src.body,
        src.meta,
        src.sources,
        src.known_as
    ]);
    if !normalize_nfc(&mut v) {
        return src.clone();
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let map = |v: &Value| v.as_object().cloned().unwrap_or_default();
    PartDraft {
        line: src.line,
        part_number: text(&v[0]),
        manufacturer: text(&v[1]),
        known_as: (v[5].is_array()).then(|| (text(&v[5][0]), text(&v[5][1]))),
        body: map(&v[2]),
        meta: map(&v[3]),
        sources: v[4]
            .as_array()
            .map(|a| a.iter().map(text).collect())
            .unwrap_or_default(),
    }
}

/// A cell's text as the format stores text: trimmed, NFC.
fn clean(s: &str) -> String {
    let mut v = Value::String(s.trim().to_owned());
    normalize_nfc(&mut v);
    match v {
        Value::String(s) => s,
        _ => unreachable!("a string stays a string"),
    }
}

/// The comparison form of a name: NFC, lower case, inner white space collapsed.
fn fold(s: &str) -> String {
    clean(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The texts of a multi-language text's JSON (a neutral string or an object of languages).
fn ml_texts(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Object(m) => m.values().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

/// What the manufacturer a person names `name` is in library `library`: the reference a part of it carries there and the
/// record to write with the part where the library has none yet. The one answer for every way a part comes into a
/// library, a file ([`Placer`]) or a sheet: the library's own record of that key or name (case aside; the first in
/// `master`'s order where an earlier program left several), else a copy of the record another library of `master` has,
/// else a new one: its key the name in capitals without spaces and punctuation, item [`manufacturer_item`], version
/// [`FIRST_VERSION`]. The records of the libraries `shared` are named directly.
///
/// # Errors
///
/// [`RowRefusal`] for a name that several records of other libraries have under different keys, or that no record can
/// have.
pub fn maker_in(
    library: Uuid,
    shared: &[Uuid],
    master: &[LibCopy<Manufacturer>],
    name: &str,
) -> Result<(LibRef, Option<LibCopy<Manufacturer>>), RowRefusal> {
    let mut makers = Makers::new(master, library, true, shared);
    let maker = match makers.named(name)? {
        Some(maker) => maker,
        None => makers.made(name, None)?.0,
    };
    Ok((maker.reference(), makers.emitted.remove(&maker.item)))
}

/// The names manufacturer `m` is found by: its key and its name in every language, case and white space aside.
fn maker_names(m: &Manufacturer) -> Vec<String> {
    let mut names = ml_texts(&serde_json::to_value(&m.name).unwrap_or_default());
    names.push(m.key.to_string());
    names.iter().map(|n| fold(n)).collect()
}

/// Whether `name` names manufacturer `m`, as [`maker_in`] finds one.
pub fn is_maker(m: &Manufacturer, name: &str) -> bool {
    maker_names(m).contains(&fold(name))
}

/// The reference to the manufacturer record `m`, at the versions compatible with the one it has.
pub fn maker_ref(m: &LibCopy<Manufacturer>) -> LibRef {
    Maker::of(m).reference()
}

/// How a manufacturer cell resolved.
#[derive(Clone)]
struct Maker {
    key: String,
    library: Uuid,
    item: Uuid,
    version: String,
}

impl Maker {
    fn of(m: &LibCopy<Manufacturer>) -> Maker {
        Maker {
            key: m.item.key.to_string(),
            library: m.library_id.as_uuid(),
            item: m.item_id.as_uuid(),
            version: m.version.clone(),
        }
    }

    fn reference(&self) -> LibRef {
        LibRef {
            library: Id::from_uuid(self.library),
            item: Id::from_uuid(self.item),
            version_req: caret(&self.version),
            extra: Default::default(),
        }
    }
}

/// The manufacturer master as lookup tables, plus the manufacturers this import creates.
struct Makers<'m> {
    /// Folded key or name → the records that have it.
    direct: BTreeMap<String, Vec<usize>>,
    /// Folded alias or brand → the records that have it.
    alias: BTreeMap<String, Vec<usize>>,
    master: &'m [LibCopy<Manufacturer>],
    /// The target library, and whether a master record of another library becomes a copy in it.
    library: Uuid,
    local: bool,
    /// The libraries whose records the parts name directly even when `local`.
    shared: &'m [Uuid],
    /// Folded name → the created manufacturer.
    created: BTreeMap<String, Maker>,
    /// Master index → its copy in the target.
    copied: BTreeMap<usize, Maker>,
    /// The manufacturer copies of the target, created or copied, by item ID.
    emitted: BTreeMap<Uuid, LibCopy<Manufacturer>>,
    /// Cell texts already reported (alias, new).
    reported: BTreeMap<String, ()>,
}

impl<'m> Makers<'m> {
    fn new(
        master: &'m [LibCopy<Manufacturer>],
        library: Uuid,
        local: bool,
        shared: &'m [Uuid],
    ) -> Makers<'m> {
        let mut direct: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut alias: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, m) in master.iter().enumerate() {
            for n in maker_names(&m.item) {
                let v = direct.entry(n).or_default();
                if !v.contains(&i) {
                    v.push(i);
                }
            }
            for a in m.item.aliases.iter().chain(&m.item.brands) {
                let v = alias.entry(fold(a.as_ref())).or_default();
                if !v.contains(&i) {
                    v.push(i);
                }
            }
        }
        Makers {
            direct,
            alias,
            master,
            library,
            local,
            shared,
            created: BTreeMap::new(),
            copied: BTreeMap::new(),
            emitted: BTreeMap::new(),
            reported: BTreeMap::new(),
        }
    }

    /// The manufacturer of master record `i`: the record itself, or its copy in the target (made on first use) when
    /// the target keeps local copies and the record is of another library.
    fn maker(&mut self, i: usize) -> Maker {
        let master = self.master;
        let m = &master[i];
        let key = m.item.key.to_string();
        let lib = m.library_id.as_uuid();
        if !self.local || lib == self.library || self.shared.contains(&lib) {
            return Maker::of(m);
        }
        if let Some(made) = self.copied.get(&i) {
            return made.clone();
        }
        let item = manufacturer_item(self.library, &key);
        let made = Maker {
            key,
            library: self.library,
            item,
            version: FIRST_VERSION.to_owned(),
        };
        self.emitted
            .entry(item)
            .or_insert_with(|| copy(self.library, item, FIRST_VERSION, m.item.clone()));
        self.copied.insert(i, made.clone());
        made
    }

    /// The records the short code `code` of a maker names: by key, name, alias or brand, but not one an earlier
    /// import made of the code alone (its name the code, and nothing else), which is no maker's name.
    fn by_code(&self, code: &str) -> Option<&Vec<usize>> {
        let f = fold(code);
        let named = |i: &usize| {
            let m = &self.master[*i];
            let names = ml_texts(&serde_json::to_value(&m.item.name).unwrap_or_default());
            m.library_id.as_uuid() == ew_interop_api::ew_schema::starter::LIBRARY
                || !m.item.aliases.is_empty()
                || !m.item.brands.is_empty()
                || !names.iter().any(|n| fold(n) == f)
        };
        (self.direct.get(&f).filter(|hits| hits.iter().any(named))).or_else(|| self.alias.get(&f))
    }

    /// The keys the maker `text` may have: of every record it names, and the one a record made of it would get.
    fn keys_of(&self, text: &str) -> Vec<String> {
        let f = fold(text);
        let hits = [&self.direct, &self.alias].map(|by| by.get(&f).into_iter().flatten());
        let mut keys: Vec<String> = Vec::new();
        for key in (hits.into_iter().flatten())
            .map(|i| self.master[*i].item.key.to_string())
            .chain([pn_search(&clean(text))])
        {
            if !key.is_empty() && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    /// Resolves a manufacturer cell: a master record's key or name, then its aliases and brands (EW-IMP-007), then
    /// what its short code `code` names, then a manufacturer this import created, else a new one (EW-IMP-005), which
    /// has the code as an alias. Two master records for one text reject the row.
    fn resolve(
        &mut self,
        text: &str,
        code: Option<&str>,
        report: &mut ImportReport,
        at: &SourceLocation,
    ) -> Result<Maker, RowRefusal> {
        let f = fold(text);
        if let Some(maker) = self.named(text)? {
            return Ok(maker);
        }
        if let Some(hits) = (self.alias.get(&f)).or_else(|| code.and_then(|c| self.by_code(c))) {
            let i = self.pick(text, hits)?;
            let m = self.maker(i);
            if self.reported.insert(format!("alias|{f}"), ()).is_none() {
                let name = self.master[i].item.name.clone();
                let name = ml_texts(&serde_json::to_value(name).unwrap_or_default())
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| m.key.clone());
                report.push(
                    ReportEntry::new(
                        Code::ALIAS_MAPPED,
                        Severity::Info,
                        CatalogSay::MakerAliased {
                            maker: ew_interop_api::Datum::from_file(text),
                            name: ew_interop_api::Datum::from_file(name),
                            key: ew_interop_api::Datum::from_file(&m.key),
                        },
                    )
                    .at(at.clone()),
                );
            }
            return Ok(m);
        }
        if let Some(m) = self.created.get(&f) {
            return Ok(m.clone());
        }
        let (maker, new) = self.made(text, code)?;
        if new {
            report.push(
                ReportEntry::new(
                    Code::imp(5),
                    Severity::Warning,
                    CatalogSay::MakerNew {
                        name: ew_interop_api::Datum::from_file(clean(text)),
                        key: ew_interop_api::Datum::from_file(&maker.key),
                    },
                )
                .at(at.clone()),
            );
            report.stats.inferred += 1;
        }
        self.created.insert(f, maker.clone());
        Ok(maker)
    }

    /// The manufacturer whose key or name `text` is; `None` where no record has it.
    fn named(&mut self, text: &str) -> Result<Option<Maker>, RowRefusal> {
        let Some(hits) = self.direct.get(&fold(text)) else {
            return Ok(None);
        };
        let i = self.pick(text, hits)?;
        Ok(Some(self.maker(i)))
    }

    /// The one of the records `hits` that `text` names.
    fn pick(&self, text: &str, hits: &[usize]) -> Result<usize, RowRefusal> {
        let master = self.master;
        let own = self.library;
        // The target's own record wins over another library's of the same name (the copy a first import
        // wrote into the target beside the master record it copies; the first where an earlier program left the target
        // the maker twice), then a single record of a library the target depends on; when the parts name a copy anyway
        // and every hit has the same key, the first hit in master order is copied (the copies other imports wrote are
        // not a choice the user has to make).
        let of = |keep: &dyn Fn(Uuid) -> bool| -> Vec<usize> {
            hits.iter()
                .copied()
                .filter(|i| keep(master[*i].library_id.as_uuid()))
                .collect()
        };
        let mine = of(&|l| l == own);
        let depended = of(&|l| self.shared.contains(&l));
        let one_key = hits
            .windows(2)
            .all(|w| master[w[0]].item.key == master[w[1]].item.key);
        match (hits, mine.as_slice(), depended.as_slice()) {
            ([one], _, _) | (_, [one, ..], _) | (_, [], [one]) => Ok(*one),
            ([first, ..], [], []) if self.local && one_key => Ok(*first),
            _ => Err(RowRefusal::Ambiguous {
                maker: text.to_owned(),
                keys: hits.iter().map(|i| master[*i].item.key.to_string()).collect(),
            }),
        }
    }

    /// The keys under which the target may hold parts of `maker`, which `text` names: its own, and those of the target's
    /// other records of that name.
    fn held_keys(&self, maker: &str, text: &str) -> Vec<String> {
        let twins = (self.direct.get(&fold(text)).into_iter().flatten())
            .map(|i| &self.master[*i])
            .filter(|m| m.library_id.as_uuid() == self.library)
            .map(|m| m.item.key.to_string())
            .filter(|k| k != maker);
        std::iter::once(maker.to_owned()).chain(twins).collect()
    }

    /// The manufacturer `text` that no record names, made in the target with its short code `code` as an alias, and
    /// whether it is new: the target's record of the same letters and digits (`A-B`, `AB`) is the same one.
    fn made(&mut self, text: &str, code: Option<&str>) -> Result<(Maker, bool), RowRefusal> {
        let library = self.library;
        let name = clean(text);
        let key = pn_search(&name);
        if key.is_empty() {
            return Err(RowRefusal::MakerWithoutLetters(text.to_owned()));
        }
        if let Err(e) = key.parse::<Ident>() {
            return Err(RowRefusal::Value(CatalogSay::RejectMakerNotIdent {
                maker: ew_interop_api::Datum::from_file(text),
                ident_why: (&e).into(),
            }));
        }
        let item = manufacturer_item(library, &key);
        let held = (self.master.iter())
            .find(|m| m.library_id.as_uuid() == library && m.item_id.as_uuid() == item)
            .or_else(|| self.emitted.get(&item));
        if let Some(m) = held {
            return Ok((Maker::of(m), false));
        }
        let mut record = json!({"key": key, "name": name});
        if let Some(c) = code.filter(|c| fold(c) != fold(text) && Ident::from_input(c).is_ok()) {
            record["aliases"] = json!([c]);
        }
        let doc: Manufacturer = serde_json::from_value(record).map_err(|e| {
            RowRefusal::Value(match refused_by_its_type(&e) {
                // A text a type of ours refused is told by its reason, as the identifiers above are.
                Some(Cause::Text(why)) => CatalogSay::RejectMakerNotIdent {
                    maker: ew_interop_api::Datum::from_file(text),
                    ident_why: (&why).into(),
                },
                _ => CatalogSay::RejectMakerUnrecordable {
                    maker: ew_interop_api::Datum::from_file(text),
                    reason: ew_interop_api::ReaderSaid::of(e.to_string()),
                },
            })
        })?;
        let record = copy(library, item, FIRST_VERSION, doc);
        let maker = Maker::of(&record);
        self.emitted.insert(item, record);
        Ok((maker, true))
    }
}

/// A decimal in the canonical `Dec3` form: `,` or `.` as the separator, at most three decimals, no needless zeros.
fn decimal(s: &str) -> Option<String> {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (int, frac) = digits.split_once(['.', ',']).unwrap_or((digits, ""));
    let ok = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() && frac.is_empty() || !ok(int) || !ok(frac) || frac.len() > 3 {
        return None;
    }
    let int = int.trim_start_matches('0');
    let frac = frac.trim_end_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    let mut out = String::new();
    if neg && (int != "0" || !frac.is_empty()) {
        out.push('-');
    }
    out.push_str(int);
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    Some(out)
}

/// A technical value: `<number> <unit>` (the space optional, `,` or `.` as the separator; the unit by its spelling or
/// its symbol, `Unit::named`) as a quantity, else an identifier. A number with a unit the format does not know does
/// not parse.
fn tech_value(column: &str, key: &str, cell: &str) -> Result<Value, CatalogSay> {
    let split = cell
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-')))
        .unwrap_or(cell.len());
    let (number, unit) = cell.split_at(split);
    // Nobody typed a file's cell, so either mark can group thousands: a number that reads two ways is never read as
    // one of the two (doc 16 §6.3).
    if let Some((as_decimal, as_thousands)) = Dec3::two_ways(number, None) {
        let with_unit =
            |d: Dec3| ew_interop_api::Datum::from_importer(format!("{d}{}", &cell[number.len()..]));
        return Err(CatalogSay::RejectTwoReadings {
            column: ew_interop_api::Datum::from_file(column),
            value: ew_interop_api::Datum::from_file(cell),
            thousands: with_unit(as_thousands),
            decimal: with_unit(as_decimal),
        });
    }
    let unit = unit.trim();
    let value = match decimal(number) {
        Some(n) if !unit.is_empty() => {
            let Some(u) = Unit::named(unit) else {
                return Err(CatalogSay::RejectTechUnit {
                    column: ew_interop_api::Datum::from_file(column),
                    value: ew_interop_api::Datum::from_file(cell),
                    symbol: ew_interop_api::Datum::from_file(unit),
                });
            };
            if let Err(e) = n.parse::<Dec3>() {
                return Err(CatalogSay::RejectTechNumber {
                    column: ew_interop_api::Datum::from_file(column),
                    value: ew_interop_api::Datum::from_file(cell),
                    number_why: (&e).into(),
                });
            }
            json!({"value": n, "unit": u.spelling()})
        }
        _ => {
            not_ident(column, cell)?;
            Value::String(cell.to_owned())
        }
    };
    let probe = json!({"key": key, "value": value});
    serde_json::from_value::<ew_interop_api::ew_schema::TechValue>(probe.clone()).map_err(|e| {
        let (column, value) = (
            ew_interop_api::Datum::from_file(column),
            ew_interop_api::Datum::from_file(cell),
        );
        // A text or a number a type of ours refused is told by its reason, as the cells above are.
        match refused_by_its_type(&e) {
            Some(Cause::Text(why)) => CatalogSay::RejectNotIdent {
                column,
                value,
                ident_why: (&why).into(),
            },
            Some(Cause::Units(why)) => CatalogSay::RejectTechNumber {
                column,
                value,
                number_why: (&why).into(),
            },
            _ => CatalogSay::RejectTechValue {
                column,
                value,
                reason: ew_interop_api::ReaderSaid::of(e.to_string()),
            },
        }
    })?;
    Ok(probe)
}

/// The type of ours that refused the value of a failed read, where the serde error is its own ([`Cause`]): what this
/// importer asks before it puts a reader's text in a refusal.
fn refused_by_its_type(e: &serde_json::Error) -> Option<Cause> {
    ew_interop_api::ew_schema::refused_cause(&e.to_string())
}

/// A cell of column `column` whose value the format stores as an identifier, checked as the format reads one.
fn not_ident(column: &str, cell: &str) -> Result<(), CatalogSay> {
    match cell.parse::<Ident>() {
        Ok(_) => Ok(()),
        Err(e) => Err(CatalogSay::RejectNotIdent {
            column: ew_interop_api::Datum::from_file(column),
            value: ew_interop_api::Datum::from_file(cell),
            ident_why: (&e).into(),
        }),
    }
}

/// The part kinds by name.
const KINDS: &[&str] = &[
    "device",
    "terminal",
    "cable",
    "wire",
    "ferrule",
    "marker",
    "duct",
    "rail",
    "busbar",
    "end_bracket",
    "enclosure",
    "mounting_plate",
    "tube",
    "accessory",
    "configured",
];

/// A part kind cell: a kind's name in any case, spaces or `-` for `_`; `None` for an empty cell (the default).
fn kind(column: &str, cell: &str) -> Result<Option<&'static str>, CatalogSay> {
    if cell.is_empty() {
        return Ok(None);
    }
    let k = cell.to_lowercase().replace([' ', '-'], "_");
    KINDS
        .iter()
        .find(|n| **n == k)
        .map(|n| Some(*n))
        .ok_or_else(|| CatalogSay::RejectKindUnknown {
            column: ew_interop_api::Datum::from_file(column),
            kind: ew_interop_api::Datum::from_file(cell),
        })
}

/// An order unit cell: `piece` (`pc`, `pcs`), `m` (`metre`, `meter`) or `set`; `None` for an empty cell.
fn unit(column: &str, cell: &str) -> Result<Option<&'static str>, CatalogSay> {
    Ok(match cell.to_lowercase().as_str() {
        "" => None,
        "piece" | "pc" | "pcs" => Some("piece"),
        "m" | "metre" | "meter" => Some("m"),
        "set" => Some("set"),
        _ => {
            return Err(CatalogSay::RejectUnitUnknown {
                column: ew_interop_api::Datum::from_file(column),
                order_unit: ew_interop_api::Datum::from_file(cell),
            });
        }
    })
}

/// The candidates of a part number cell: "A / B" (a `/` with white space on both sides) names two parts
/// (FR-PRT-004), never one.
fn candidates(pn: &str) -> Vec<String> {
    let parts: Vec<String> = pn.split(" / ").map(clean).filter(|p| !p.is_empty()).collect();
    if parts.len() > 1 { parts } else { vec![clean(pn)] }
}

/// The columns of the sheet each mapped member reads, with the report entries of unmapped and missing columns.
fn bind(
    sheet: &SheetTable,
    map: &ColumnMap,
    file: &str,
    report: &mut ImportReport,
    host: bool,
) -> Result<Vec<(Member, usize)>, ImportError> {
    // Without a host only the plain members are read: any other is refused before a row is.
    if !host && let Some((member, _)) = map.columns().find(|(m, _)| !m.plain()) {
        return Err(ImportError::Said {
            file: file.to_owned(),
            row: None,
            line: None,
            say: ew_interop_api::RefuseSay::MapMemberNeedsFields {
                member: ew_interop_api::PartMember::of(member),
            }
            .into(),
        });
    }
    let mut by_header: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, h) in sheet.headers.iter().enumerate() {
        if !h.is_empty() {
            by_header.entry(h.as_str()).or_default().push(i);
        }
    }
    let mut bound = Vec::new();
    let mut used = vec![false; sheet.headers.len()];
    for (member, header) in map.columns() {
        match by_header.get(header).map(Vec::as_slice) {
            Some([i]) => {
                bound.push((member.clone(), *i));
                used[*i] = true;
            }
            Some(_) => {
                return Err(ImportError::Said {
                    file: file.to_owned(),
                    row: None,
                    line: None,
                    say: ew_interop_api::RefuseSay::ColumnTwice {
                        header: ew_interop_api::Datum::from_file(header),
                    }
                    .into(),
                });
            }
            None if member.required() => {
                return Err(ImportError::Said {
                    file: file.to_owned(),
                    row: None,
                    line: None,
                    say: ew_interop_api::RefuseSay::MapColumnMissing {
                        header: ew_interop_api::Datum::from_file(header),
                        member: ew_interop_api::PartMember::of(member),
                    }
                    .into(),
                });
            }
            None => report.push(
                ReportEntry::new(
                    Code::DROPPED_BY_DESIGN,
                    Severity::Warning,
                    CatalogSay::MapColumnMissing {
                        header: ew_interop_api::Datum::from_file(header),
                        member: ew_interop_api::PartMember::of(member),
                    },
                )
                .at(SourceLocation {
                    file: file.to_owned(),
                    member: Some(header.to_owned()),
                    ..SourceLocation::default()
                }),
            ),
        }
    }
    for (i, h) in sheet.headers.iter().enumerate() {
        if !used[i] && !h.is_empty() {
            report.push(
                ReportEntry::new(
                    Code::DROPPED_BY_DESIGN,
                    Severity::Info,
                    CatalogSay::ColumnUnmapped {
                        header: ew_interop_api::Datum::from_file(h),
                    },
                )
                .at(SourceLocation {
                    file: file.to_owned(),
                    member: Some(h.clone()),
                    ..SourceLocation::default()
                }),
            );
        }
    }
    if let Some(say) = sheet.above_said() {
        report.push(
            ReportEntry::new(Code::DROPPED_BY_DESIGN, Severity::Warning, say).at(SourceLocation {
                file: file.to_owned(),
                ..SourceLocation::default()
            }),
        );
    }
    if sheet.overhang > 0 {
        report.push(
            ReportEntry::new(
                Code::DROPPED_BY_DESIGN,
                Severity::Info,
                CatalogSay::RowsBeyondHeader {
                    count: sheet.overhang.into(),
                },
            )
            .at(SourceLocation {
                file: file.to_owned(),
                ..SourceLocation::default()
            }),
        );
    }
    Ok(bound)
}

/// One row's values by member, cleaned; an error cell of a mapped column rejects the row.
fn values(
    row: &table::TableRow,
    bound: &[(Member, usize)],
    headers: &[String],
) -> Result<BTreeMap<Member, String>, RowRefusal> {
    let mut out = BTreeMap::new();
    for (m, i) in bound {
        match &row.cells[*i] {
            Cell::Error(e) => {
                return Err(RowRefusal::ErrorCell {
                    column: headers[*i].clone(),
                    error: e.to_string(),
                });
            }
            Cell::Text(t) => {
                let t = clean(t);
                if !t.is_empty() {
                    out.insert(m.clone(), t);
                }
            }
        }
    }
    Ok(out)
}

/// The part's JSON members that do not depend on the part number (all but `meta`, `manufacturer` and
/// `part_number`).
fn body(
    v: &BTreeMap<Member, String>,
    headers: &BTreeMap<Member, String>,
) -> Result<Map<String, Value>, CatalogSay> {
    let col = |m: &Member| headers.get(m).cloned().unwrap_or_else(|| m.name());
    let get = |f: &str| v.get(&Member::field(f));
    let mut out = Map::new();
    if let Some(k) = kind(
        &col(&Member::field("kind")),
        get("kind").map_or("", String::as_str),
    )? {
        out.insert("kind".into(), json!(k));
    }
    for name in ["type_designation", "order_number"] {
        if let Some(t) = get(name) {
            not_ident(&col(&Member::field(name)), t)?;
            out.insert(name.into(), json!(t));
        }
    }
    if let Some(g) = get("gtin") {
        if !(g.bytes().all(|b| b.is_ascii_digit()) && [8, 12, 13, 14].contains(&g.len())) {
            return Err(CatalogSay::RejectGtin {
                column: ew_interop_api::Datum::from_file(col(&Member::field("gtin"))),
                value: ew_interop_api::Datum::from_file(g),
            });
        }
        out.insert("gtin".into(), json!(g));
    }
    if let Some(t) = get("description") {
        out.insert("description".into(), json!(t));
    }
    let mut langs = Map::new();
    for (m, t) in v {
        if let Member::Description(lang) = m {
            langs.insert(lang.clone(), json!(t));
        }
    }
    if !langs.is_empty() {
        out.insert("description".into(), Value::Object(langs));
    }
    let mut tech = Vec::new();
    let mut free = Vec::new();
    for (m, t) in v {
        match m {
            Member::TechData(key) => tech.push(tech_value(&col(m), key, t)?),
            Member::FreeProp(key) => free.push(json!({"key": key, "value": t})),
            _ => {}
        }
    }
    if !tech.is_empty() {
        out.insert("tech_data".into(), Value::Array(tech));
    }
    if !free.is_empty() {
        out.insert("free_props".into(), Value::Array(free));
    }
    if let Some(u) = unit(
        &col(&Member::field("unit")),
        get("unit").map_or("", String::as_str),
    )? {
        out.insert("unit".into(), json!(u));
    }
    Ok(out)
}

/// A row's plain members `body` over the part held of its maker and number: each filled cell in its place, a description
/// by its language and a technical value and a free property by its key; every other value of the held part stays.
fn row_over(held: Option<&LibCopy<Part>>, body: &Map<String, Value>) -> Map<String, Value> {
    let Some(Value::Object(mut out)) = held.and_then(|h| serde_json::to_value(&h.item).ok()) else {
        return body.clone();
    };
    for (member, value) in body {
        match (out.get_mut(member), value) {
            (Some(Value::Object(held)), Value::Object(langs)) => {
                held.extend(langs.iter().map(|(l, t)| (l.clone(), t.clone())));
            }
            (Some(Value::Array(held)), Value::Array(rows)) => {
                for row in rows {
                    match held.iter_mut().find(|h| h.get("key") == row.get("key")) {
                        Some(h) => *h = row.clone(),
                        None => held.push(row.clone()),
                    }
                }
            }
            _ => {
                out.insert(member.clone(), value.clone());
            }
        }
    }
    out
}

/// Whether two parts are equal but for their import date and source and what they remember of a file.
fn same_content(new: &Part, held: &Part) -> bool {
    let mut a = new.clone();
    a.as_read = held.as_read.clone();
    a.meta.as_of = held.meta.as_of;
    a.meta.sources = held.meta.sources.clone();
    a == *held
}

/// Reads a mapped parts table (CSV or XLSX, told apart by content) into part documents of `target.library`
/// (FR-PRT-016).
///
/// Every part is `LibCopy<Part>` with the item ID [`part_item`]`(library, manufacturer key, pn_norm)` (where that ID
/// holds another number, one of 0.5.0, the name and the key end in `|`), the copy ID
/// `v5(NS_LIBCOPY, library ‖ item)`, `meta.key = "<manufacturer key>.<pn_norm>"` in lower case, `meta.sources` the
/// file's name and `meta.as_of` the target's date. The manufacturer cell resolves through `master` (key or name;
/// aliases and brands, reported EW-IMP-007); a name no record knows becomes a new manufacturer of the target
/// (EW-IMP-005), returned in [`PartsImport::manufacturers`]. The part's `manufacturer` reference names the record's
/// library and item; with [`CatalogTarget::local_manufacturers`] a record of another library is copied into the target
/// and the reference names the copy, which is returned in [`PartsImport::manufacturers`] too.
///
/// Rows: **new**; **updated** (the row's values over the part the target holds of its maker and number, whose other
/// values, pieces, pins and sources stay, make other content: the held version, or its next patch
/// version with `target.bump`); **unchanged** (the held document is returned as it is); **duplicate** (an earlier row
/// with the same manufacturer and `pn_norm` and the same content); **rejected**, with the reason: no part number, no
/// manufacturer, an unknown kind or order unit, a value that does not parse, an error cell, a duplicate with other
/// content (EW-IMP-002). A part number "A / B" gives two candidates, each flagged (EW-IMP-005), never one number.
/// Unmapped columns are reported (EW-IMP-004), not guessed. Pure: the same bytes, map, master and target give the
/// same result.
///
/// # Errors
///
/// [`ImportError::LimitExceeded`] for an input above `target.limits.max_input_bytes` (checked before parsing), a
/// workbook that unpacks to more, too many rows, columns or too long a cell; [`ImportError::Malformed`] for a table
/// that cannot be read (not UTF-8, a broken quote, not a workbook, no such sheet, no header row) or whose header row
/// lacks the map's manufacturer or part-number column or repeats a mapped column; [`ImportError::Unsupported`] for a
/// ZIP64 workbook.
pub fn parse_parts(
    input: &ImportInput,
    map: &ColumnMap,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
    lay: &Lay<'_>,
) -> Result<PartsImport, ImportError> {
    parse_parts_built(input, map, master, target, lay, None)
}

/// What the host built of a row.
#[derive(Clone, PartialEq, Debug)]
pub struct Built {
    /// The part's JSON form.
    pub part: Map<String, Value>,
    /// The filled cells of the row that the part does not hold, each as the message kind that says why (a field the
    /// part's kind has not, a cell that another column of the row wins over): the report says them of the row, in the
    /// order they are given.
    pub left_out: Vec<CatalogSay>,
}

/// What builds a row's part where the host knows a part's fields (the window's Parts): from the row's texts by member
/// and the part the target holds of the row's maker and number (the row's columns lay over it), the part's JSON form
/// with the cells it left out, or why not, as a message kind. It reads every member, [`Member::Like`] and the fields
/// beyond [`Member::PLAIN`] too.
pub type Build<'a> =
    dyn Fn(&BTreeMap<Member, String>, Option<&LibCopy<Part>>) -> Result<Built, CatalogSay> + 'a;

/// [`parse_parts`] with the host's `build`: each row's part is built by it from the row's texts over the held part,
/// instead of from the plain members alone; the maker, the number, the item ID and what the row is to the target (new,
/// updated, unchanged, duplicate, rejected) are told as [`parse_parts`] tells them. Without `build` a map that names a
/// member beyond the plain ones is refused.
///
/// # Errors
///
/// As [`parse_parts`].
pub fn parse_parts_built(
    input: &ImportInput,
    map: &ColumnMap,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
    lay: &Lay<'_>,
    build: Option<&Build<'_>>,
) -> Result<PartsImport, ImportError> {
    let bytes = input.bytes();
    let size = bytes.len() as u64;
    let format = SourceFormat::detect(bytes);
    let names: Vec<&str> = map.columns().map(|(_, header)| header).collect();
    let sheet = table::read_sheet(
        bytes,
        format,
        map.sheet.as_deref(),
        table::TableKind::List,
        &names,
        &target.limits,
    )?;
    let file = input.name().to_owned();
    let mut report = ImportReport::new(
        IMPORTER_ID,
        IMPORTER_VERSION,
        SourceInfo {
            name: file.clone(),
            sha256: input.sha256(),
            size,
            format: format.name().to_owned(),
            format_version: None,
            detail: None,
        },
    );
    let bound = bind(&sheet, map, &file, &mut report, build.is_some())?;
    let headers: BTreeMap<Member, String> = bound
        .iter()
        .map(|(m, i)| (m.clone(), sheet.headers[*i].clone()))
        .collect();
    let mut placer = Placer::new(report, &file, master, target, lay);
    for row in &sheet.rows {
        if row
            .cells
            .iter()
            .all(|c| c.text().trim().is_empty() && matches!(c, Cell::Text(_)))
        {
            continue;
        }
        let pn_cell = match &row.cells[bound
            .iter()
            .find(|(m, _)| *m == Member::field("part_number"))
            .map_or(0, |(_, i)| *i)]
        {
            Cell::Text(t) => clean(t),
            Cell::Error(_) => String::new(),
        };
        let v = match values(row, &bound, &sheet.headers) {
            Ok(v) => v,
            Err(why) => {
                placer.reject(row.line, &pn_cell, false, why);
                continue;
            }
        };
        let Some(pn) = v.get(&Member::field("part_number")).cloned() else {
            placer.reject(row.line, "", false, RowRefusal::NoPartNumber);
            continue;
        };
        let Some(maker_text) = v.get(&Member::field("manufacturer")).cloned() else {
            placer.reject(row.line, &pn, false, RowRefusal::NoManufacturer);
            continue;
        };
        let draft = PartDraft {
            line: row.line,
            part_number: pn.clone(),
            manufacturer: maker_text,
            sources: vec![file.clone()],
            ..PartDraft::default()
        };
        if let Some(build) = build {
            placer.place_built(&draft, &v, build);
            continue;
        }
        match body(&v, &headers) {
            Ok(body) => placer.place_built(&draft, &v, &|_, held| {
                Ok(Built {
                    part: row_over(held, &body),
                    left_out: Vec::new(),
                })
            }),
            Err(why) => placer.reject(row.line, &pn, false, RowRefusal::Value(why)),
        }
    }
    Ok(placer.finish())
}

/// The parts of a source placed in a target one by one: the manufacturer resolved, the part number split and
/// normalised, the item ID minted, duplicates and held parts told (new, updated, unchanged, duplicate, rejected). The
/// one rule of every parts import ([`parse_parts`], the EPLAN readers): a source only decides what a part is, as a
/// [`PartDraft`].
pub struct Placer<'a> {
    file: String,
    target: &'a CatalogTarget<'a>,
    makers: Makers<'a>,
    rows: Vec<RowOutcome>,
    parts: Vec<LibDocument>,
    /// (manufacturer key, pn_norm) → (line, the part as first read).
    seen: BTreeMap<Form, (u32, Part)>,
    forms: BTreeMap<Uuid, Vec<Form>>,
    read: BTreeMap<Uuid, Part>,
    report: ImportReport,
    lay: &'a Lay<'a>,
}

impl<'a> Placer<'a> {
    /// A placer into `target` for the source `file` (its name, for locations), with the manufacturer master `master`
    /// and the report `report` the source's reader began; `lay` lays each part over the one the target holds.
    pub fn new(
        report: ImportReport,
        file: &str,
        master: &'a [LibCopy<Manufacturer>],
        target: &'a CatalogTarget<'a>,
        lay: &'a Lay<'a>,
    ) -> Placer<'a> {
        Placer {
            file: file.to_owned(),
            target,
            makers: Makers::new(master, target.library, target.local_manufacturers, target.shared),
            rows: Vec::new(),
            parts: Vec::new(),
            seen: BTreeMap::new(),
            forms: BTreeMap::new(),
            read: BTreeMap::new(),
            report,
            lay,
        }
    }

    /// The report so far, for the reader's own findings.
    pub fn report_mut(&mut self) -> &mut ImportReport {
        &mut self.report
    }

    fn at(&self, line: u32, item: Option<&str>) -> SourceLocation {
        SourceLocation {
            file: self.file.clone(),
            item: item.map(str::to_owned),
            line: Some(line),
            ..SourceLocation::default()
        }
    }

    /// Rejects a part (EW-IMP-002) with the reason; `candidate`: one of the candidates of an "A / B" number.
    pub fn reject(&mut self, line: u32, pn: &str, candidate: bool, why: RowRefusal) {
        let entry = ReportEntry::new(Code::MALFORMED_ITEM, Severity::Error, why.say())
            .at(self.at(line, (!pn.is_empty()).then_some(pn)));
        self.report.push(entry);
        self.report.stats.dropped += 1;
        self.rows.push(RowOutcome {
            line,
            part_number: pn.to_owned(),
            item: None,
            candidate,
            status: RowStatus::Rejected(why),
            left_out: Vec::new(),
            laid: Vec::new(),
            stays: Vec::new(),
        });
    }

    /// Places the part (or the candidates of its "A / B" number) of `src`.
    pub fn place(&mut self, src: &PartDraft) {
        self.place_with(src, None);
    }

    /// Places the part of a row whose part the host builds ([`Build`]) from `texts`, over the part the target holds of
    /// its maker and number; `src` gives the row's line, number, maker and sources.
    pub fn place_built(&mut self, src: &PartDraft, texts: &BTreeMap<Member, String>, build: &Build<'_>) {
        self.place_with(src, Some((texts, build)));
    }

    fn place_with(&mut self, src: &PartDraft, built: Option<(&BTreeMap<Member, String>, &Build<'_>)>) {
        let src = &composed(src);
        let (line, pn) = (src.line, src.part_number.as_str());
        if pn.trim().is_empty() {
            self.reject(line, "", false, RowRefusal::NoPartNumber);
            return;
        }
        if src.manufacturer.trim().is_empty() {
            self.reject(line, pn, false, RowRefusal::NoManufacturer);
            return;
        }
        let target = self.target;
        let library = target.library;
        let at_pn = self.at(line, Some(pn));
        let names = candidates(pn);
        let split = names.len() > 1;
        // What the part may be held as: under its maker's keys, then under those of the source's own words, by its
        // number and by the source's. The one place that compares the two.
        let own_keys = self.makers.keys_of(&src.manufacturer);
        let forms: Vec<Form> = match &src.known_as {
            Some((code, number)) if !split => {
                let mut keys = own_keys.clone();
                keys.extend(
                    self.makers
                        .keys_of(code)
                        .into_iter()
                        .filter(|k| !own_keys.contains(k)),
                );
                (keys.into_iter())
                    .flat_map(|k| [pn, number.as_str()].map(|n| (k.clone(), pn_norm(n))))
                    .collect()
            }
            _ => Vec::new(),
        };
        let held_as = (forms.iter()).find_map(|(k, n)| {
            (target.existing)(part_item(library, k, n))
                .filter(|h| !another(h, n))
                .map(|h| (k.clone(), h))
        });
        let code = src.known_as.as_ref().map(|(code, _)| code.as_str());
        let (maker_key, manufacturer) = match &held_as {
            // Held under the source's code alone: it keeps that maker, and no other is made for it.
            Some((key, h)) if !own_keys.contains(key) => (
                key.clone(),
                serde_json::to_value(&h.item.manufacturer).unwrap_or_default(),
            ),
            _ => match (self.makers).resolve(&src.manufacturer, code, &mut self.report, &at_pn) {
                Ok(m) => (
                    m.key.clone(),
                    serde_json::to_value(m.reference()).unwrap_or_default(),
                ),
                Err(why) => {
                    self.reject(line, pn, false, why);
                    return;
                }
            },
        };
        let held_keys = self.makers.held_keys(&maker_key, &src.manufacturer);
        if split {
            self.report.push(
                ReportEntry::new(
                    Code::imp(5),
                    Severity::Warning,
                    CatalogSay::PartNumberSplit {
                        number: ew_interop_api::Datum::from_file(pn),
                        count: names.len().into(),
                        candidates: ew_interop_api::Datum::from_file(names.join(" / ")),
                    },
                )
                .at(at_pn),
            );
            self.report.stats.inferred += 1;
        }
        for name in names {
            let norm = pn_norm(&name);
            if norm.is_empty() {
                self.reject(line, &name, split, RowRefusal::NumberWithoutLetters(name.clone()));
                continue;
            }
            let mut named = norm.clone();
            if (target.existing)(part_item(library, &maker_key, &named)).is_some_and(|h| another(&h, &norm)) {
                named.push('|');
            }
            let item = part_item(library, &maker_key, &named);
            let mut meta = src.meta.clone();
            meta.insert(
                "key".into(),
                json!(format!("{}.{}", maker_key.to_lowercase(), named.to_lowercase())),
            );
            meta.insert("sources".into(), json!(src.sources));
            if let Some(d) = target.as_of {
                meta.insert("as_of".into(), json!(d));
            }
            // A built part lays the row over the held part, whose identity (its facts, maker and number) it keeps.
            let find = || {
                (held_as.as_ref().map(|(_, h)| h.clone())).or_else(|| {
                    (held_keys.iter()).find_map(|key| {
                        (target.existing)(part_item(library, key, &norm)).filter(|h| !another(h, &norm))
                    })
                })
            };
            let held_first = built.and_then(|_| find());
            let mut left_out = Vec::new();
            let mut part = match built {
                Some((texts, build)) => match build(texts, held_first.as_ref()) {
                    Ok(b) => {
                        left_out = b.left_out;
                        b.part
                    }
                    Err(why) => {
                        self.reject(line, &name, split, RowRefusal::Host(why));
                        continue;
                    }
                },
                None => src.body.clone(),
            };
            match &held_first {
                Some(h) => {
                    for m in ["meta", "manufacturer", "part_number"] {
                        let held = serde_json::to_value(&h.item).unwrap_or_default();
                        if let Some(v) = held.get(m) {
                            part.insert(m.into(), v.clone());
                        }
                    }
                    if let (Some(d), Some(Value::Object(meta))) = (target.as_of, part.get_mut("meta")) {
                        meta.insert("as_of".into(), json!(d));
                    }
                }
                None => {
                    if let Err(e) = name.parse::<Ident>() {
                        let why = RowRefusal::Value(CatalogSay::RejectNumberNotIdent {
                            number: ew_interop_api::Datum::from_file(&name),
                            ident_why: (&e).into(),
                        });
                        self.reject(line, &name, split, why);
                        continue;
                    }
                    part.insert("meta".into(), Value::Object(meta));
                    part.insert("manufacturer".into(), manufacturer.clone());
                    part.insert("part_number".into(), json!(name));
                }
            }
            let part: Part = match serde_json::from_value(Value::Object(part)) {
                Ok(p) => p,
                Err(e) => {
                    let why = RowRefusal::Value(CatalogSay::RejectValueUnparsed {
                        reason: ew_interop_api::ReaderSaid::of(e.to_string()),
                    });
                    self.reject(line, &name, split, why);
                    continue;
                }
            };
            let dedupe = (maker_key.clone(), norm.clone());
            if let Some((first, earlier)) = self.seen.get(&dedupe) {
                let first = *first;
                // Where a part comes from is no value of it: files chosen together name their own.
                let mut alike = part.clone();
                alike.meta.sources.clone_from(&earlier.meta.sources);
                if *earlier == alike {
                    let entry = ReportEntry::new(
                        Code::DROPPED_BY_DESIGN,
                        Severity::Info,
                        CatalogSay::RowRepeats { line: first.into() },
                    )
                    .at(self.at(line, Some(&name)));
                    self.report.push(entry);
                    self.rows.push(RowOutcome {
                        line,
                        part_number: name,
                        item: Some(item),
                        candidate: split,
                        status: RowStatus::Duplicate { of_line: first },
                        left_out: Vec::new(),
                        laid: Vec::new(),
                        stays: Vec::new(),
                    });
                } else {
                    self.reject(line, &name, split, RowRefusal::Repeats { line: first });
                }
                continue;
            }
            self.seen.insert(dedupe, (line, part.clone()));
            let held = held_first.or_else(find);
            let over = (self.lay)(held.as_ref(), &part);
            for stays in &over.stays {
                let say = ew_interop_api::EplanSay::LeftAsMade {
                    part: ew_interop_api::Datum::from_file(&name),
                    line: stays.clone(),
                };
                let entry = ReportEntry::new(Code::imp(211), Severity::Info, say);
                self.report.push(entry.at(self.at(line, Some(&name))));
            }
            let (read, part) = (part, over.part);
            let (status, doc) = match held {
                None => (RowStatus::New, copy(library, item, FIRST_VERSION, part)),
                Some(held) if same_content(&part, &held.item) => (RowStatus::Unchanged, held),
                Some(held) => {
                    let version = if target.bump {
                        match ew_interop_api::ew_schema::next_patch(&held.version) {
                            Some(v) => v,
                            None => {
                                let why = RowRefusal::NoNextVersion(held.version.clone());
                                self.reject(line, &name, split, why);
                                continue;
                            }
                        }
                    } else {
                        held.version.clone()
                    };
                    // The held part's own item, which the target may hold under another ID than the one minted here
                    // (a part made by hand, found by its maker and number).
                    (
                        RowStatus::Updated {
                            from: held.version.clone(),
                            version: version.clone(),
                        },
                        copy(library, held.item_id.as_uuid(), &version, part),
                    )
                }
            };
            let item = doc.item_id.as_uuid();
            self.read.insert(item, read);
            if !forms.is_empty() {
                let mut forms = forms.clone();
                // The maker it resolved to first: a master record may have the name under another key.
                forms.insert(0, (maker_key.clone(), norm));
                self.forms.insert(item, forms);
            }
            // What the host left out of the row is said of the row once its part is taken.
            let left_out: Vec<ew_interop_api::Say> = left_out.into_iter().map(Into::into).collect();
            for say in &left_out {
                self.report.push(
                    ReportEntry::new(Code::DROPPED_BY_DESIGN, Severity::Warning, say.clone())
                        .at(self.at(line, Some(&name))),
                );
            }
            self.rows.push(RowOutcome {
                line,
                part_number: name,
                item: Some(item),
                candidate: split,
                status,
                left_out,
                laid: over.laid,
                stays: over.stays,
            });
            self.parts.push(LibDocument::Part(doc));
        }
    }

    /// The import: the parts and the manufacturers they name, the outcome of every part and the report.
    pub fn finish(self) -> PartsImport {
        let Placer {
            makers,
            rows,
            parts,
            forms,
            read,
            mut report,
            ..
        } = self;
        // By item ID (the map's order).
        let manufacturers: Vec<LibCopy<Manufacturer>> = makers.emitted.into_values().collect();
        report
            .stats
            .per_kind
            .insert("part".into(), u32::try_from(parts.len()).unwrap_or(u32::MAX));
        if !manufacturers.is_empty() {
            report.stats.per_kind.insert(
                "manufacturer".into(),
                u32::try_from(manufacturers.len()).unwrap_or(u32::MAX),
            );
        }
        PartsImport {
            parts,
            manufacturers: manufacturers.into_iter().map(LibDocument::Manufacturer).collect(),
            rows,
            forms,
            read,
            files: Vec::new(),
            report,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_become_canonical() {
        for (cell, want) in [
            ("2,5", Some("2.5")),
            ("2.50", Some("2.5")),
            ("040", Some("40")),
            ("0.000", Some("0")),
            ("-1,25", Some("-1.25")),
            ("1.2345", None),
            ("1.2.3", None),
            ("", None),
            ("x", None),
        ] {
            assert_eq!(decimal(cell).as_deref(), want, "{cell}");
        }
    }

    #[test]
    fn tech_values_are_quantities_or_identifiers() {
        assert_eq!(
            tech_value("", "i_n", "40 A").unwrap(),
            json!({"key": "i_n", "value": {"value": "40", "unit": "A"}})
        );
        assert_eq!(
            tech_value("", "csa", "2,5mm²").unwrap()["value"],
            json!({"value": "2.5", "unit": "mm2"})
        );
        assert_eq!(tech_value("", "curve", "C").unwrap()["value"], json!("C"));
        assert!(matches!(
            tech_value("", "i_n", "40 Amp"),
            Err(CatalogSay::RejectTechUnit { .. })
        ));
        // Every unit of the format, by its spelling or its symbol (`mm`, `piece` and `set` were refused).
        assert_eq!(
            tech_value("", "d_outer", "8.5 mm").unwrap()["value"],
            json!({"value": "8.5", "unit": "mm"})
        );
        assert_eq!(
            tech_value("", "pack", "10 pc").unwrap()["value"],
            json!({"value": "10", "unit": "piece"})
        );
    }

    #[test]
    fn kinds_units_and_versions() {
        assert_eq!(kind("", "End bracket"), Ok(Some("end_bracket")));
        assert_eq!(kind("", ""), Ok(None));
        assert!(kind("", "gizmo").is_err());
        assert_eq!(unit("", "PCS"), Ok(Some("piece")));
        assert!(unit("", "box").is_err());
        assert_eq!(caret("0.3.1"), "^0.3");
        assert_eq!(caret("2.0.0"), "^2");
    }

    #[test]
    fn a_slash_with_spaces_splits_a_part_number() {
        assert_eq!(candidates("A9P52610 / A9P52616"), ["A9P52610", "A9P52616"]);
        assert_eq!(candidates("1492-SP1B/060"), ["1492-SP1B/060"]);
        assert_eq!(pn_norm("5SY4 204-7"), "5SY42047");
    }
}
