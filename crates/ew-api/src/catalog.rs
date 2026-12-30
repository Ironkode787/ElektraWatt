// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts import's front door: the column maps saved per source, the input read with its
//! size checked first, the manufacturer master from the libraries, and the two targets:
//!
//! - **a project** ([`Session::catalog_parts`]): the parts as project-local copies, ready for `parts.import` (as
//!   built: a held key is skipped, nothing is updated);
//! - **a writable library** ([`import_into_library`]): a library write through [`library::Registry::write`] under
//!   the library's lock, the import date a parameter (doc 07 §3.6). Changed content under a held version is refused
//!   before anything is written unless the import bumps it (doc 05 §13.1).
//!
//! A library write is a front-end operation: it takes the registry by `&mut`, which only the
//! shell and the CLI hold ([`Session::libraries_mut`]); no command, command log, script or MCP tool reaches it.

use std::path::{Path, PathBuf};

pub use ew_interop_api::{ImportError, ImportInput, ImportReport, Limits, ReportEntry, Severity};
pub use ew_schema::{Date, DateFormat};
use ew_schema::{Kind, LibCopy, LibDocument, LibRef, Manufacturer, Part};

pub use ew_import_catalog::{
    CatalogTarget, ColumnMap, IMPORTER_ID, Lay, MapError, Member, PartsImport, RowCounts, RowOutcome,
    RowRefusal, RowStatus, SourceFormat, TableColumn, TableKind, check_source_key, parse_parts,
    table_columns, table_limits,
};

use crate::commands::ImportParts;
use crate::part_store::{Functions, Word, put};
use crate::{Session, library};

/// The directory of the saved column maps below the configuration directory.
pub const MAPS_DIR: &str = "imports";

/// Why a parts import did not happen.
#[derive(Debug)]
pub enum CatalogError {
    /// A file could not be read or written (its name, the error).
    Io(String, std::io::Error),
    /// A source key that is not a file name.
    SourceKey(ew_interop_api::Say),
    /// The column map is not usable.
    Map(MapError),
    /// The table was refused as a whole.
    Import(ImportError),
    /// The front door refused the import: the importer panicked.
    Refused(crate::import::Refusal),
    /// The library refused the write (read-only, locked, stale lock, other content under a published version, I/O).
    Library(library::LibraryError),
    /// Parts changed under their held version and the import does not bump, each in words: its line where the table
    /// has one, its part number and its version (`line 2: A9P52610 (1.0.0)`), in row order. Nothing was written.
    NeedsBump(Vec<crate::Text>),
}

/// The words of the error in `lang`, every variant by its own: a refusal of the table, a column map and a source key as
/// a finding is worded; the operating system's own text for a file; a held version that needs a bump (only the command
/// line writes a library from a table) by a text of its own. A library's error is the library's own English here: the
/// window words it by `library_error` before it asks for these words.
impl crate::import::Said for CatalogError {
    fn said(&self, lang: &str) -> String {
        match self {
            CatalogError::Import(e) => crate::import::refusal_said(e, lang),
            CatalogError::Refused(r) => r.said(lang),
            CatalogError::Map(e) => crate::import::said(&e.say(), lang),
            CatalogError::SourceKey(say) => crate::import::said(say, lang),
            CatalogError::Io(name, e) => format!("{name}: {e}"),
            CatalogError::Library(e) => e.to_string(),
            CatalogError::NeedsBump(rows) => {
                let rows: Vec<String> = rows.iter().map(|row| crate::import::text_in(row, lang)).collect();
                let words = crate::package::counted(key!("catalog-needs-bump"), rows.len())
                    .with("rows", rows.join("; "));
                crate::import::text_in(&words, lang)
            }
        }
    }
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::Io(name, e) => write!(f, "{name}: {e}"),
            CatalogError::SourceKey(say) => write!(f, "{say}"),
            CatalogError::Map(e) => write!(f, "{e}"),
            CatalogError::Import(e) => write!(f, "{}", e.say()),
            CatalogError::Refused(r) => write!(f, "{r:?}"),
            CatalogError::Library(e) => write!(f, "{e}"),
            CatalogError::NeedsBump(_) => f.write_str(&crate::import::Said::said_by_default(self)),
        }
    }
}

impl std::error::Error for CatalogError {}

impl From<MapError> for CatalogError {
    fn from(e: MapError) -> CatalogError {
        CatalogError::Map(e)
    }
}

impl From<crate::import::Refusal> for CatalogError {
    fn from(r: crate::import::Refusal) -> CatalogError {
        match r {
            crate::import::Refusal::Import(e) => CatalogError::Import(e),
            other => CatalogError::Refused(other),
        }
    }
}

impl From<ImportError> for CatalogError {
    fn from(e: ImportError) -> CatalogError {
        CatalogError::Import(e)
    }
}

pub(crate) fn base_name(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The source key a table file proposes (the column-mapping step's pre-filled key): the file stem in lower
/// case with every character [`check_source_key`] refuses as `-`, a leading `.` dropped, at most 64 characters;
/// `parts` for a stem that leaves nothing. `Supplier A.csv` gives `supplier-a`.
pub fn source_key_for(file_name: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().to_lowercase());
    let key: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let key: String = key.trim_start_matches('.').chars().take(64).collect();
    if key.is_empty() { "parts".to_owned() } else { key }
}

/// The file of the map saved for `source_key`: `<config_dir>/imports/<source key>.toml`.
///
/// # Errors
///
/// [`CatalogError::SourceKey`] for a key that is not a file name ([`check_source_key`]).
pub fn map_path(config_dir: &Path, source_key: &str) -> Result<PathBuf, CatalogError> {
    check_source_key(source_key).map_err(CatalogError::SourceKey)?;
    Ok(config_dir.join(MAPS_DIR).join(format!("{source_key}.toml")))
}

/// Saves `map` for `source_key` (creating `imports/`), replacing an earlier one; returns the file.
///
/// # Errors
///
/// [`CatalogError::SourceKey`], or [`CatalogError::Io`] when the file cannot be written.
pub fn save_column_map(
    config_dir: &Path,
    source_key: &str,
    map: &ColumnMap,
) -> Result<PathBuf, CatalogError> {
    let path = map_path(config_dir, source_key)?;
    let io = |e| CatalogError::Io(format!("{source_key}.toml"), e);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(&path, map.to_toml()).map_err(io)?;
    Ok(path)
}

/// The largest map file read (a map names a few dozen columns).
const MAX_MAP_BYTES: u64 = 1024 * 1024;

/// Reads the map file `path`, without a field it names that no column goes to (a map saved before such a field was
/// refused, `crate::parts_set::column_map`): the file is read all the same, and each field left out comes back with why,
/// for the person to read.
///
/// # Errors
///
/// [`CatalogError::Io`] when it cannot be read or is larger than 1 MiB, [`CatalogError::Map`] when it is not a map.
pub fn read_column_map(path: &Path) -> Result<(ColumnMap, Vec<MapError>), CatalogError> {
    let name = base_name(path);
    let len = std::fs::metadata(path)
        .map_err(|e| CatalogError::Io(name.clone(), e))?
        .len();
    if len > MAX_MAP_BYTES {
        return Err(CatalogError::Import(ImportError::LimitExceeded {
            say: ew_interop_api::RefuseSay::LimitOf {
                limit_what: ew_interop_api::LimitWhat::FileSize,
                file: ew_interop_api::Datum::from_file(name.as_str()),
                limit: MAX_MAP_BYTES.into(),
            }
            .into(),
        }));
    }
    let text = std::fs::read_to_string(path).map_err(|e| CatalogError::Io(name, e))?;
    Ok(crate::parts_set::fitted_map(ColumnMap::from_toml(&text)?))
}

/// The map saved for `source_key` ([`save_column_map`]), and the fields it named that are left out
/// ([`read_column_map`]).
///
/// # Errors
///
/// As [`map_path`] and [`read_column_map`].
pub fn load_column_map(
    config_dir: &Path,
    source_key: &str,
) -> Result<(ColumnMap, Vec<MapError>), CatalogError> {
    read_column_map(&map_path(config_dir, source_key)?)
}

/// Reads the table `path` as an import input, named by its base name (never a path). A file larger than
/// `limits.max_input_bytes` (the loader's 512 MiB, doc 05 §3.6) is refused before it is read.
///
/// # Errors
///
/// [`CatalogError::Io`] when it cannot be read, [`CatalogError::Import`] for an oversized file.
pub fn read_input(path: &Path, limits: &Limits) -> Result<ImportInput, CatalogError> {
    let name = base_name(path);
    let len = std::fs::metadata(path)
        .map_err(|e| CatalogError::Io(name.clone(), e))?
        .len();
    if len > limits.max_input_bytes {
        return Err(CatalogError::Import(ImportError::LimitExceeded {
            say: ew_interop_api::RefuseSay::LimitOf {
                limit_what: ew_interop_api::LimitWhat::FileSize,
                file: ew_interop_api::Datum::from_file(name.as_str()),
                limit: limits.max_input_bytes.into(),
            }
            .into(),
        }));
    }
    let bytes = std::fs::read(path).map_err(|e| CatalogError::Io(name.clone(), e))?;
    ImportInput::new(&name, bytes)
        .map_err(|e| CatalogError::Io(name, std::io::Error::new(std::io::ErrorKind::InvalidInput, e)))
}

/// Every manufacturer record of the installed libraries (deprecated ones included, so an old list still resolves),
/// in the search's order: the master list a parts import resolves manufacturer names through.
pub fn manufacturer_master(reg: &library::Registry) -> Vec<LibCopy<Manufacturer>> {
    let q = library::ItemQuery {
        kinds: vec![Kind::Manufacturer],
        include_inactive: true,
        ..library::ItemQuery::default()
    };
    reg.search_items(&q)
        .into_iter()
        .filter_map(|h| {
            let r = LibRef {
                library: ew_ids::Id::from_uuid(h.library),
                item: ew_ids::Id::from_uuid(h.item),
                version_req: format!("={}", h.version),
                extra: Default::default(),
            };
            match reg.resolve(&r).ok()? {
                LibDocument::Manufacturer(m) => Some(m),
                _ => None,
            }
        })
        .collect()
}

/// The part `item` of `library` as the registry holds it, at any version.
fn held_part(reg: &library::Registry, library: ew_ids::Uuid, item: ew_ids::Uuid) -> Option<LibCopy<Part>> {
    let r = LibRef {
        library: ew_ids::Id::from_uuid(library),
        item: ew_ids::Id::from_uuid(item),
        version_req: "*".into(),
        extra: Default::default(),
    };
    match reg.resolve(&r).ok()? {
        LibDocument::Part(p) => Some(p),
        _ => None,
    }
}

/// The key of the manufacturer record `r` names in `reg`.
pub(crate) fn maker_key(reg: &library::Registry, r: &LibRef) -> Option<String> {
    match reg.resolve(r).ok()? {
        LibDocument::Manufacturer(m) => Some(m.item.key.to_string()),
        _ => None,
    }
}

/// `parts` by the item ID an import mints in `library` for their maker (its key, of `key_of`) and number, so that a
/// part made by hand is found as an imported one is: what every parts import finds the parts of its target by. An
/// imported part is also found by its own ID, which its maker or number may have left since.
pub(crate) fn by_maker_and_number(
    library: ew_ids::Uuid,
    parts: impl IntoIterator<Item = LibCopy<Part>>,
    key_of: impl Fn(&LibRef) -> Option<String>,
) -> std::collections::BTreeMap<ew_ids::Uuid, LibCopy<Part>> {
    let mut by = std::collections::BTreeMap::new();
    let mut own = Vec::new();
    for p in parts {
        if let Some(key) = key_of(&p.item.manufacturer) {
            let norm = ew_interop_api::pn_norm(p.item.part_number.as_str());
            let minted = ew_import_catalog::part_item(library, &key, &norm);
            if p.item_id.as_uuid() == minted {
                by.insert(minted, p);
                continue;
            }
            by.entry(minted).or_insert_with(|| p.clone());
        }
        own.push(p);
    }
    for p in own {
        by.entry(p.item_id.as_uuid()).or_insert(p);
    }
    by
}

/// A parts import into a library: what was read and, when anything was written, the write's report.
#[derive(Debug)]
pub struct LibraryImport {
    /// The import: parts, new manufacturers, rows and report.
    pub import: PartsImport,
    /// The write; `None` when the import held no part or manufacturer to write.
    pub write: Option<library::WriteReport>,
    /// The parts that are drawn as other pieces than before, by number, each with what it was and is in words.
    pub redrawn: Vec<(String, crate::Text)>,
}

/// Imports a parts table into the writable library `library` (`ew lib import parts`): the parts with
/// their new manufacturers, through [`library::Registry::write`] (the lock, the shards, the manifest last). A second
/// import of a changed list updates the items in place (same item IDs); a part whose content changed under its
/// held version is refused for the whole file ([`CatalogError::NeedsBump`], nothing written) unless `bump`, which
/// writes it as the next patch version. The master list is every manufacturer of the registry.
///
/// The library's lock (doc 05 §7.4): a lock another live session holds refuses the write
/// ([`library::LibraryError::Locked`]); a stale one refuses it too ([`library::LibraryError::Stale`]) unless
/// `take_over`, the user's explicit confirmation, takes it over first. A live lock is never taken over.
///
/// A front-end operation (module documentation).
///
/// # Errors
///
/// [`CatalogError::Import`] for a refused table, [`CatalogError::NeedsBump`], [`CatalogError::Library`] for a
/// library that is not installed (`NotFound`), read-only, locked or stale-locked, or a write that fails.
pub fn import_into_library(
    reg: &mut library::Registry,
    library: ew_ids::Uuid,
    input: &ImportInput,
    map: &ColumnMap,
    as_of: Option<Date>,
    bump: bool,
    take_over: bool,
) -> Result<LibraryImport, CatalogError> {
    import_parts_into_library(
        reg,
        library,
        (input.name(), input.bytes().len() as u64),
        &table_limits(),
        (as_of, bump, take_over),
        Word::Table,
        &|target, master, lay| parse_parts(input, map, master, target, lay),
    )
}

/// What reads a source into the parts of a target: the target, the manufacturer master and how a part is laid over the
/// one the target holds in, the import out.
pub type PartsReader<'a> =
    dyn Fn(&CatalogTarget<'_>, &[LibCopy<Manufacturer>], &Lay<'_>) -> Result<PartsImport, ImportError> + 'a;

/// [`import_into_library`] for any source of parts: `parse` reads the source into the parts of the target (the
/// library's held parts and its limits are the target's), `source` is the file's name and size, `write` is the import
/// date, whether it bumps changed parts and whether it takes a stale lock over. The EPLAN readers
/// ([`crate::eplan::parts_import`]) write through it.
///
/// # Errors
///
/// As [`import_into_library`].
pub fn import_parts_into_library(
    reg: &mut library::Registry,
    library: ew_ids::Uuid,
    source: (&str, u64),
    limits: &Limits,
    write: (Option<Date>, bool, bool),
    word: Word,
    parse: &PartsReader<'_>,
) -> Result<LibraryImport, CatalogError> {
    let (as_of, bump, take_over) = write;
    let part = LibraryPart::take(reg, library, word)?;
    let import = part.parse(source, limits, (as_of, bump), parse)?;
    part.write(reg, import, take_over)
}

/// What a parts import into a library reads of the registry: the library, the manufacturer master, the
/// libraries it shares manufacturers with and the parts it holds. Taken on the thread that holds the registry, so that
/// the parse ([`LibraryPart::parse`]) can run on another; the write ([`LibraryPart::write`]) is the registry's again.
#[derive(Clone, Debug)]
pub struct LibraryPart {
    library: ew_ids::Uuid,
    master: Vec<LibCopy<Manufacturer>>,
    shared: Vec<ew_ids::Uuid>,
    held: std::collections::BTreeMap<ew_ids::Uuid, LibCopy<Part>>,
    /// The same parts as an import finds them ([`by_maker_and_number`]).
    found: std::collections::BTreeMap<ew_ids::Uuid, LibCopy<Part>>,
    /// The function definitions of those parts, which a part is laid over them by.
    functions: Functions,
    /// Whose word the source is.
    word: Word,
}

impl LibraryPart {
    /// The registry's part for an import into the writable library `library` of a source whose word is `word`.
    ///
    /// # Errors
    ///
    /// [`CatalogError::Library`] for a library that is not installed (`NotFound`) or read-only.
    pub fn take(
        reg: &library::Registry,
        library: ew_ids::Uuid,
        word: Word,
    ) -> Result<LibraryPart, CatalogError> {
        let info = reg
            .libraries()
            .into_iter()
            .find(|l| l.id == library)
            .ok_or(CatalogError::Library(library::LibraryError::NotFound))?;
        if !info.writable {
            return Err(CatalogError::Library(library::LibraryError::ReadOnly));
        }
        let held = held_parts(reg, library);
        Ok(LibraryPart {
            library,
            found: by_maker_and_number(library, held.values().cloned(), |r| maker_key(reg, r)),
            master: manufacturer_master(reg),
            // A part names a manufacturer record of another library only when the target's manifest `depends`
            // names that library; else the import writes a copy of the record into the target, and the part names
            // the copy.
            shared: reg.depends(library),
            functions: Functions::of(reg, held.values().map(|h| &h.item)),
            word,
            held,
        })
    }

    /// Reads the source through `parse` against what the registry held when it was taken: the import's front door
    /// (its limits, a panic refused), then the refusal of changed content under a held version without `bump`.
    /// `source` is the file's name and size, `read` the import date and whether it bumps changed parts.
    ///
    /// # Errors
    ///
    /// As [`import_into_library`], without the write's.
    pub fn parse(
        &self,
        source: (&str, u64),
        limits: &Limits,
        read: (Option<Date>, bool),
        parse: &PartsReader<'_>,
    ) -> Result<PartsImport, CatalogError> {
        let (as_of, bump) = read;
        let import = {
            let held = |item| self.found.get(&item).cloned();
            let target = CatalogTarget {
                library: self.library,
                as_of,
                bump,
                limits: *limits,
                existing: &held,
                local_manufacturers: true,
                shared: &self.shared,
            };
            let sizes = [source.1];
            crate::import::front_door(source.0, &sizes, &target.limits, None, || {
                parse(&target, &self.master, &self.functions.lay(self.word))
            })?
        };
        let stale: Vec<crate::Text> = import
            .needs_bump()
            .iter()
            .map(|r| {
                let version = match &r.status {
                    RowStatus::Updated { from, .. } => from.as_str(),
                    _ => "",
                };
                text!(
                    "catalog-needs-bump-row",
                    r.line.to_string(),
                    r.part_number.to_string(),
                    version
                )
            })
            .collect();
        if !stale.is_empty() {
            return Err(CatalogError::NeedsBump(stale));
        }
        Ok(import)
    }

    /// Writes `import` (of [`LibraryPart::parse`]) into the library through [`library::Registry::write`] (the lock,
    /// the shards, the manifest last), the library as it is now: a part whose held copy changed since the part was
    /// taken is laid again over the copy held now, as that copy's next patch version (its own for the same content), so
    /// a write meanwhile is never written over nor under. `take_over` takes a stale lock over first.
    ///
    /// # Errors
    ///
    /// [`CatalogError::Library`] for a library that is locked, stale-locked or gone, or a write that fails;
    /// [`CatalogError::NeedsBump`] for a held version that has no next patch version.
    pub fn write(
        &self,
        reg: &mut library::Registry,
        mut import: PartsImport,
        take_over: bool,
    ) -> Result<LibraryImport, CatalogError> {
        let library = self.library;
        let now = held_parts(reg, library);
        let functions = Functions::of(reg, now.values().map(|h| &h.item));
        let mut stale = Vec::new();
        let mut redrawn = Vec::new();
        for doc in &mut import.parts {
            let LibDocument::Part(p) = doc else {
                continue;
            };
            let item = p.item_id.as_uuid();
            let (then, held) = (self.held.get(&item), now.get(&item));
            let mark = |c: &LibCopy<Part>| (c.version.clone(), c.sha256);
            let since = held.filter(|h| then.map(mark) != Some(mark(h)));
            if let (Some(h), Some(read)) = (since, import.read.get(&item)) {
                let over = put(Some(&h.item), read, self.word, &[], &functions).over(&functions);
                let copy = LibCopy {
                    item: over.part,
                    ..p.clone()
                };
                *p = crate::part_new::finish(copy, LibDocument::Part);
                if let Some(row) = import.rows.iter_mut().find(|r| r.item == Some(item)) {
                    (row.laid, row.stays) = (over.laid, over.stays);
                }
            }
            if let Some(h) = held
                && let Some(line) = crate::part_pieces::redrawn(None, &h.item, &p.item)
            {
                redrawn.push((p.item.part_number.to_string(), line));
            }
            if let Some(h) = since {
                if h.sha256 == p.sha256 {
                    p.version.clone_from(&h.version);
                } else if let Some(next) = ew_schema::next_patch(&h.version) {
                    p.version = next;
                } else {
                    // A part and its version are data: no words of the program.
                    stale.push(crate::Text::bare(format!(
                        "{} ({})",
                        p.item.part_number.as_str(),
                        h.version
                    )));
                }
            }
        }
        if !stale.is_empty() {
            return Err(CatalogError::NeedsBump(stale));
        }
        let docs: Vec<LibDocument> = import
            .manufacturers
            .iter()
            .chain(&import.parts)
            .cloned()
            .collect();
        if docs.is_empty() {
            return Ok(LibraryImport {
                import,
                write: None,
                redrawn,
            });
        }
        if take_over {
            reg.take_over_stale(library).map_err(CatalogError::Library)?;
        }
        let write = write_parts(reg, library, &docs, &import.files).map_err(CatalogError::Library)?;
        Ok(LibraryImport {
            import,
            write: Some(write),
            redrawn,
        })
    }
}

/// Writes `docs` into the library `library` with the document files the import brings: the library keeps those of
/// parts it does not have yet (doc 07 §3.6).
pub(crate) fn write_parts(
    reg: &mut library::Registry,
    library: ew_ids::Uuid,
    docs: &[LibDocument],
    files: &[ew_interop_api::SourceFile],
) -> Result<library::WriteReport, library::LibraryError> {
    let files: Vec<library::DocumentFile<'_>> = (files.iter())
        .map(|f| library::DocumentFile {
            name: &f.name,
            bytes: &f.bytes,
        })
        .collect();
    reg.write_with_files(library, docs, &files)
}

/// The parts the library `library` holds, by item ID, each as the registry resolves it at any version.
fn held_parts(
    reg: &library::Registry,
    library: ew_ids::Uuid,
) -> std::collections::BTreeMap<ew_ids::Uuid, LibCopy<Part>> {
    reg.documents(library, Kind::Part)
        .iter()
        .filter_map(|d| match d {
            LibDocument::Part(p) => held_part(reg, library, p.item_id.as_uuid()),
            _ => None,
        })
        .map(|p| (p.item_id.as_uuid(), p))
        .collect()
}

impl Session {
    /// Reads a parts table for this project (`ew import parts --map`): the parts as project-local copies (the
    /// project's ID as their library), the manufacturers resolved through `master` ([`manufacturer_master`] of
    /// [`Session::libraries`] in the shell, of the `--company` tiers in the CLI), the project's own part copies as
    /// what the target holds. Returns the import and the `parts.import` command of its
    /// new parts (`None` when there is none): `parts.import` creates them in one undoable step and skips a key the
    /// project holds; it never updates a part (updating is the previewed `library.update`). The command embeds the
    /// manufacturer copies the new parts name: the manufacturers the import creates and the project's
    /// copies of the master records they resolve to (`parts.import` skips one the project holds).
    ///
    /// # Errors
    ///
    /// [`Refusal`](crate::import::Refusal) for a table refused as a whole or an importer that panicked.
    pub fn catalog_parts(
        &self,
        input: &ImportInput,
        map: &ColumnMap,
        master: &[LibCopy<Manufacturer>],
        as_of: Option<Date>,
    ) -> Result<(PartsImport, Option<ImportParts>), crate::import::Refusal> {
        let query = self.query();
        let project = query.project().id.as_uuid();
        let parts = query.parts().iter().map(|(_, c)| (**c).clone());
        let held = by_maker_and_number(project, parts, |r| {
            (query.manufacturers().iter())
                .find(|(_, m)| {
                    (m.library_id.as_uuid(), m.item_id.as_uuid()) == (r.library.as_uuid(), r.item.as_uuid())
                })
                .map(|(_, m)| m.item.key.to_string())
        });
        let existing = |item| held.get(&item).cloned();
        let target = CatalogTarget {
            library: project,
            as_of,
            bump: false,
            limits: table_limits(),
            existing: &existing,
            local_manufacturers: true,
            shared: &[],
        };
        let sizes = [input.bytes().len() as u64];
        let import = crate::import::front_door(input.name(), &sizes, &target.limits, None, || {
            let functions = self.functions_of(&query, held.values().map(|h| &h.item));
            parse_parts(input, map, master, &target, &functions.lay(Word::Table))
        })?;
        let new: std::collections::BTreeSet<_> = import
            .rows
            .iter()
            .filter(|r| r.status == RowStatus::New)
            .filter_map(|r| r.item)
            .collect();
        let parts: Vec<&LibDocument> = import
            .parts
            .iter()
            .filter(|d| matches!(d, LibDocument::Part(p) if new.contains(&p.item_id.as_uuid())))
            .collect();
        let named: std::collections::BTreeSet<_> = parts
            .iter()
            .filter_map(|d| match d {
                LibDocument::Part(p) => Some(p.item.manufacturer.item),
                _ => None,
            })
            .collect();
        let makers = import
            .manufacturers
            .iter()
            .filter(|d| matches!(d, LibDocument::Manufacturer(m) if named.contains(&m.item_id)));
        let copies: Vec<serde_json::Value> = if parts.is_empty() {
            Vec::new()
        } else {
            parts
                .into_iter()
                .chain(makers)
                .map(|d| serde_json::to_value(d).unwrap_or_default())
                .collect()
        };
        let cmd = (!copies.is_empty()).then_some(ImportParts { copies });
        Ok((import, cmd))
    }
}
