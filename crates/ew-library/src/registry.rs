// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! [`Registry`]: the opened tiers, the one resolver and the search index (§7).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ew_format::{FileHash, Limits};
use ew_ids::Uuid;
use ew_schema::{AssetFormat, AssetRef, Kind, LibDocument, LibRef, Sha256, semver_core, sha256_mentions};
use rusqlite::Transaction;
use serde_json::Value;

use crate::document::{DocumentError, DocumentFile, check_document};
use crate::index::{INDEX_FILE, Index, IndexState, LibState, MfrText, texts};
use crate::lock::{self, LockPolicy};
use crate::manifest::{LibManifest, MANIFEST};
use crate::record::{
    ASSETS_DIR, Entry, Parsed, PathRole, ShardKey, asset_path, classify, identity, join, parse_records,
    read_file, record_line, records_file,
};
use crate::search::{ItemHit, ItemQuery, PartHit, PartQuery};
use crate::{FormatError, LibraryError, LibraryTiers, Tier};
use crate::{starter, starter_parts};
use ew_store::file::{Staged, temp_beside, write_replacing};
use ew_store::lock::Identity;

/// The pseudo path of the compiled-in starter library in the index.
const STARTER_PATH: &str = "<compiled-in>";
/// The pseudo file of the compiled-in starter library.
const STARTER_FILE: &str = "starter";
/// The pseudo path of the compiled-in system library of starter parts in the index.
const STARTER_PARTS_PATH: &str = "<compiled-in>/ew-starter-parts";

/// What [`Registry::libraries`] reports per library.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LibraryInfo {
    /// The library ID.
    pub id: Uuid,
    /// The human key.
    pub key: String,
    /// The display name.
    pub name: String,
    /// The tier.
    pub tier: Tier,
    /// The library's version.
    pub version: String,
    /// The default licence of its items.
    pub licence: String,
    /// Whether the registry accepts writes (company and user tiers).
    pub writable: bool,
    /// The directory; `None` for a compiled-in library (the starter and the starter parts).
    pub path: Option<PathBuf>,
    /// The manifest generation.
    pub generation: u64,
    /// The index state after the last open, write or rebuild.
    pub index: IndexState,
    /// Files and lines skipped (the library stays usable without them), and other notes.
    pub findings: Vec<String>,
}

impl LibraryInfo {
    /// The name a person reads for the library: its display name, else its key, else its folder's name. A library the
    /// program makes always has a name and a key; a hand-made manifest without them is called by its folder.
    pub fn display_name(&self) -> String {
        let folder = self
            .path
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        [self.name.trim(), self.key.trim(), folder.trim()]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default()
            .to_owned()
    }
}

/// The lines a write brings, by shard and item: the item's version and line, `None` for an item taken out.
type Incoming = BTreeMap<ShardKey, BTreeMap<Uuid, Option<(String, String)>>>;

/// What a [`Registry::write`] did.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WriteReport {
    /// The library's generation after the write (unchanged when nothing changed).
    pub generation: u64,
    /// Items new to the library.
    pub added: Vec<Uuid>,
    /// Items written at a new version.
    pub updated: Vec<Uuid>,
    /// Items the library already held with the same version and content.
    pub unchanged: Vec<Uuid>,
    /// Items taken out of the library ([`Registry::remove`]).
    pub deleted: Vec<Uuid>,
    /// Files written.
    pub written: Vec<String>,
    /// Files removed (replaced shards and leftovers of an interrupted write).
    pub removed: Vec<String>,
    /// The search index failed to take the committed write, with the reason: the write stands, and the index is
    /// brought up to date on the next open or write.
    pub index_error: Option<String>,
}

#[derive(Debug)]
struct Lib {
    info: LibraryInfo,
    /// `None` for the compiled-in starter.
    manifest: Option<LibManifest>,
    /// The files of a compiled-in `.ewlib` library (the starter parts) as `(path, text)`.
    compiled: Option<&'static [(&'static str, &'static str)]>,
}

impl Lib {
    fn dir(&self) -> Option<&Path> {
        self.info.path.as_deref()
    }

    /// The manifest's records files by shard.
    fn shards(&self) -> BTreeMap<ShardKey, Vec<String>> {
        let mut out: BTreeMap<ShardKey, Vec<String>> = BTreeMap::new();
        if let Some(m) = &self.manifest {
            for path in m.files.keys() {
                if let Ok(PathRole::Records(k)) = classify(path) {
                    out.entry(k).or_default().push(path.clone());
                }
            }
        }
        out
    }

    /// The manifest's records files of the shard `key`, found by how their names start: a look-up of one item reads
    /// no other name of the manifest. [`Self::shards`] reads them all, which a resolve did for every item, so a list
    /// of parts took their number squared.
    fn shard_files(&self, key: ShardKey) -> impl Iterator<Item = &String> {
        let stem = key.stem();
        (self.manifest.iter())
            .flat_map(move |m| {
                let stem = stem.clone();
                (m.files.range(stem.clone()..))
                    .map(|(path, _)| path)
                    .take_while(move |path| path.starts_with(&stem))
            })
            .filter(move |path| classify(path) == Ok(PathRole::Records(key)))
    }

    /// The files the index tracks: the manifest's, or the starter's pseudo file.
    fn files(&self) -> BTreeMap<String, [u8; 32]> {
        match &self.manifest {
            Some(m) => m.files.clone(),
            None => BTreeMap::from([(STARTER_FILE.to_owned(), starter_hash())]),
        }
    }

    fn index_path(&self) -> String {
        match (self.dir(), self.compiled) {
            (Some(d), _) => d.display().to_string(),
            (None, Some(_)) => STARTER_PARTS_PATH.to_owned(),
            (None, None) => STARTER_PATH.to_owned(),
        }
    }
}

/// The hash over the compiled-in starter's keys and texts: changes whenever a starter item does.
fn starter_hash() -> [u8; 32] {
    let mut all = Vec::new();
    for i in starter::items() {
        all.extend_from_slice(i.key.as_bytes());
        all.push(0);
        all.extend_from_slice(i.json.as_bytes());
        all.push(0);
    }
    ew_format::sha256(&all)
}

/// The starter's entries.
fn starter_entries() -> Vec<Entry> {
    starter::items()
        .iter()
        .filter_map(|i| {
            let doc = LibDocument::from_json(i.json).ok()?;
            let (_, item, version) = identity(&doc)?;
            let line = record_line(&doc).ok()?;
            Some(Entry {
                item,
                version,
                line,
                doc,
            })
        })
        .collect()
}

/// The opened tiers and the search index: the one resolver of library references.
pub struct Registry {
    tiers: LibraryTiers,
    libs: Vec<Lib>,
    starter: BTreeMap<Uuid, LibDocument>,
    index: Mutex<Index>,
    me: Identity,
    limits: Limits,
    findings: Vec<String>,
    held_locks: BTreeSet<PathBuf>,
    /// The records files read so far, by library and path, with the manifest hash they were read under
    /// ([`Registry::load_file`]).
    parsed: Mutex<ParsedFiles>,
}

/// The parsed records files by (library, path), with the hash of the bytes they were parsed from.
type ParsedFiles = BTreeMap<(Uuid, String), ([u8; 32], Arc<Parsed>)>;

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("libraries", &self.libs.len())
            .field("findings", &self.findings)
            .finish_non_exhaustive()
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        for dir in std::mem::take(&mut self.held_locks) {
            let _ = lock::release(&dir, &self.me);
        }
    }
}

/// The library directories a tier path names: itself when it holds `library.json`, else its `*.ewlib` children
/// (directories, never links) in byte order of their names.
fn library_dirs(path: &Path) -> Vec<PathBuf> {
    if path.join(MANIFEST).is_file() {
        return vec![path.to_path_buf()];
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| e.file_name().to_string_lossy().ends_with(".ewlib"))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// A note for each records file of the library directory `dir` (its `*.jsonl` files and those of its kind directories)
/// that its manifest `m` does not list, in path order: the reader reads only listed files, so a file added by hand is
/// otherwise silently not there. Temporary files of a write, which the next write removes, are left out.
fn unlisted_files(dir: &Path, m: &LibManifest) -> Vec<String> {
    let mut notes = Vec::new();
    for rel_dir in std::iter::once(None).chain(crate::record::kind_dirs().into_iter().map(|(d, _)| Some(d))) {
        let at = rel_dir.map_or_else(|| dir.to_path_buf(), |d| dir.join(d));
        let Ok(entries) = std::fs::read_dir(&at) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".jsonl") || (rel_dir.is_some() && name.ends_with(".json")))
            .filter(|name| !name.contains(".tmp-"))
            .collect();
        names.sort();
        for name in names {
            let rel = rel_dir.map_or_else(|| name.clone(), |d| format!("{d}/{name}"));
            if !m.files.contains_key(&rel) {
                notes.push(format!(
                    "{rel}: library.json does not list it, so it is not read; a file added by hand is read once \
                     library.json lists it with its SHA-256"
                ));
            }
        }
    }
    notes
}

/// Reads and checks `dir`'s manifest.
fn open_manifest(dir: &Path, limits: &Limits) -> Result<LibManifest, String> {
    check_manifest(&read_file(dir, MANIFEST, limits.max_manifest_bytes)?, limits)
}

/// Parses and checks a manifest's bytes.
fn check_manifest(bytes: &[u8], limits: &Limits) -> Result<LibManifest, String> {
    let m = LibManifest::parse(bytes)?;
    if !m.readable() {
        return Err(format!(
            "library.json needs reader format {} (this reader: {})",
            m.min_reader,
            ew_schema::FORMAT
        ));
    }
    if m.files.len() > limits.max_files {
        return Err(format!(
            "library.json lists {} files, more than the limit",
            m.files.len()
        ));
    }
    Ok(m)
}

/// The semantic-version order of `a` and `b` (build metadata ignored; a pre-release orders before its release, and
/// pre-release identifiers compare numerically or else as text, numeric ones first), `None` when either does not
/// parse as `X.Y.Z[-pre][+build]`.
pub(crate) fn version_order(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    fn parse(v: &str) -> Option<([u64; 3], Option<&str>)> {
        let pre = v.split('+').next()?.split_once('-').map(|(_, p)| p);
        Some((semver_core(v)?, pre))
    }
    let ((ca, pa), (cb, pb)) = (parse(a)?, parse(b)?);
    Some(ca.cmp(&cb).then_with(|| match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            let (mut xs, mut ys) = (x.split('.'), y.split('.'));
            loop {
                match (xs.next(), ys.next()) {
                    (None, None) => break Ordering::Equal,
                    (None, Some(_)) => break Ordering::Less,
                    (Some(_), None) => break Ordering::Greater,
                    (Some(p), Some(q)) => {
                        let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                            (Ok(m), Ok(n)) => m.cmp(&n),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => p.cmp(q),
                        };
                        if o != Ordering::Equal {
                            break o;
                        }
                    }
                }
            }
        }
    }))
}

/// Whether `version` satisfies the semantic-version requirement `req`: `*` or empty, `^X[.Y[.Z]]` (also bare, as
/// Cargo reads it), `~X[.Y[.Z]]`, `=X.Y.Z`. A requirement or version this reader cannot parse matches nothing.
pub fn version_matches(req: &str, version: &str) -> bool {
    fn parse(v: &str) -> Option<Vec<u64>> {
        let core = v.split(['-', '+']).next()?;
        let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
        parts.filter(|p| (1..=3).contains(&p.len()))
    }
    let Some(v) = semver_core(version).map(Vec::from) else {
        return false;
    };
    let req = req.trim();
    if req.is_empty() || req == "*" {
        return true;
    }
    let (op, rest) = match req.as_bytes()[0] {
        b'^' | b'~' | b'=' => (req.as_bytes()[0], req[1..].trim()),
        _ => (b'^', req),
    };
    let Some(r) = parse(rest) else {
        return false;
    };
    let lower: Vec<u64> = (0..3).map(|i| r.get(i).copied().unwrap_or(0)).collect();
    if v < lower {
        return false;
    }
    match op {
        b'=' => r.len() == 3 && v == lower,
        b'~' => {
            if r.len() == 1 {
                v[0] == r[0]
            } else {
                v[0] == r[0] && v[1] == r[1]
            }
        }
        _ => {
            // Caret: the leftmost non-zero component of the requirement stays.
            match (r.len(), lower[0], lower[1]) {
                (1, _, _) => v[0] == r[0],
                (2, 0, _) => v[0] == 0 && v[1] == r[1],
                (2, _, _) => v[0] == r[0],
                (_, 0, 0) => v == lower,
                (_, 0, _) => v[0] == 0 && v[1] == lower[1],
                _ => v[0] == lower[0],
            }
        }
    }
}

/// Every `LibRef`-shaped object inside a JSON value (a macro's fragment).
fn refs_in(v: &Value, out: &mut Vec<(Uuid, Uuid, String)>) {
    match v {
        Value::Object(m) => {
            if let (Some(Value::String(l)), Some(Value::String(i)), Some(Value::String(r))) =
                (m.get("library"), m.get("item"), m.get("version_req"))
                && let (Ok(l), Ok(i)) = (Uuid::try_parse(l), Uuid::try_parse(i))
            {
                out.push((l, i, r.clone()));
            }
            m.values().for_each(|x| refs_in(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| refs_in(x, out)),
        _ => {}
    }
}

/// The references a document pulls into its closure (doc 05 §13.2), as `(library, item, version requirement)`: a part
/// its template FnDefs, its pieces' and its bus symbol, its macros, its accessories, a cabinet's mounting plate and its
/// manufacturer; a symbol its FnDef; a macro the symbols, FnDefs, parts and forms its fragment names.
pub fn closure_refs(doc: &LibDocument) -> Vec<(Uuid, Uuid, String)> {
    let r = |x: &LibRef| (x.library.as_uuid(), x.item.as_uuid(), x.version_req.clone());
    match doc {
        LibDocument::Part(c) => {
            let mut out: Vec<_> = c.item.function_template.iter().map(|t| r(&t.fndef)).collect();
            // The symbol a piece is drawn with (doc 07 §2.5) comes with the part.
            out.extend(
                c.item
                    .function_template
                    .iter()
                    .filter_map(|t| t.symbol.as_ref())
                    .map(r),
            );
            // His own bus symbol (doc 10 §2.7) comes with the part.
            out.extend(c.item.bus_symbol.as_ref().map(r));
            out.extend(c.item.macros.iter().map(|m| r(&m.macro_ref)));
            out.extend(c.item.accessories.iter().map(|a| r(&a.part)));
            // A cabinet's mounting plate (doc 07 §3.1) comes with the cabinet.
            out.extend(
                c.item
                    .sections
                    .enclosure
                    .as_ref()
                    .and_then(|e| e.plate.as_ref())
                    .map(r),
            );
            out.push(r(&c.item.manufacturer));
            out
        }
        LibDocument::Symbol(c) => vec![r(&c.item.fndef)],
        LibDocument::Macro(c) => {
            let mut out = Vec::new();
            if let Ok(v) = serde_json::to_value(&c.item.variants) {
                refs_in(&v, &mut out);
            }
            out
        }
        _ => Vec::new(),
    }
}

/// The closure order of §12 item 3 after the item itself: FnDefs, symbols, parts, forms, manufacturers, macros.
fn closure_rank(doc: &LibDocument) -> u8 {
    match doc.kind() {
        Some(Kind::Fndef) => 0,
        Some(Kind::Symbol) => 1,
        Some(Kind::Part) => 2,
        Some(Kind::Form) => 3,
        Some(Kind::Manufacturer) => 4,
        _ => 5,
    }
}

fn io(e: std::io::Error) -> LibraryError {
    LibraryError::Io(e.to_string())
}

/// Whether `child` lies at or under `parent` (lexically, both made absolute where possible).
fn under(child: &Path, parent: &Path) -> bool {
    let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    abs(child).starts_with(abs(parent))
}

impl Registry {
    /// Opens the tiers and the index, reindexing what changed. A library that cannot be read is
    /// left out with a finding ([`Registry::findings`]); an index that cannot be used is deleted and rebuilt.
    pub fn open(tiers: &LibraryTiers) -> Result<Registry, LibraryError> {
        let path = tiers.cache.join(INDEX_FILE);
        let mut last = None;
        for attempt in 0..2 {
            let (index, _) = Index::open_file_with(&path, attempt > 0)?;
            let mut reg = Registry::with_index(tiers.clone(), index);
            match reg.reindex_all(false) {
                Ok(()) => return Ok(reg),
                Err(e) => {
                    // A failing index is never trusted: deleted and built once more from scratch.
                    drop(reg);
                    crate::index::remove_index_files(&path);
                    last = Some(e);
                }
            }
        }
        Err(last.unwrap_or(LibraryError::Index("the index could not be built".into())))
    }

    /// A registry of the compiled-in libraries only (the starter and the starter parts), with the index in memory
    /// (no tiers configured).
    pub fn starter_only() -> Registry {
        let index = Index::in_memory().unwrap_or_else(|e| panic!("an in-memory SQLite database: {e}"));
        let mut reg = Registry::with_index(LibraryTiers::default(), index);
        reg.libs.retain(|l| l.dir().is_none());
        if let Err(e) = reg.reindex_all(false) {
            reg.findings.push(format!("index: {e}"));
        }
        reg
    }

    fn with_index(tiers: LibraryTiers, index: Index) -> Registry {
        let limits = Limits::default();
        let mut findings = Vec::new();
        let starter_docs: BTreeMap<Uuid, LibDocument> =
            starter_entries().into_iter().map(|e| (e.item, e.doc)).collect();
        let mut libs = vec![Lib {
            info: LibraryInfo {
                id: ew_schema::starter::LIBRARY,
                key: starter::KEY.to_owned(),
                name: "ElektraWatt starter library".to_owned(),
                tier: Tier::System,
                // 0.2.0: the plc_address slot of the coil, valve coil, pushbutton and selector;
                // 0.3.0: the same slot on the lamp, position switch and 5/2 valve;
                // 0.4.0: the fluid power model: the port roles of the 5/2 valve and the cylinder, the 5/2
                // valve's solenoid as the new `ew.fn.valve-solenoid`, the valve symbol's process-tag fallback, the module
                // overview's tag above the valve glyphs;
                // 0.4.1: the one-pole on/off switch in the manual-command category, class S.
                version: "0.4.1".to_owned(),
                licence: "CC-BY-SA-4.0".to_owned(),
                writable: false,
                path: None,
                generation: 0,
                index: IndexState::Fresh,
                findings: Vec::new(),
            },
            manifest: None,
            compiled: None,
        }];
        let mut seen: BTreeSet<Uuid> = BTreeSet::from([ew_schema::starter::LIBRARY]);
        // The system library of starter parts, compiled in: a new project reaches its parts with no
        // library configured. The same directory installed as a system library is the shipped copy of it.
        let compiled_parts = crate::starter_parts_library();
        match LibManifest::parse(starter_parts::MANIFEST.as_bytes()) {
            Ok(m) => {
                seen.insert(m.id);
                libs.push(Lib {
                    info: LibraryInfo {
                        id: m.id,
                        key: m.key.clone(),
                        name: m.name.clone(),
                        tier: Tier::System,
                        version: m.version.clone(),
                        licence: m.licence.clone(),
                        writable: false,
                        path: None,
                        generation: m.generation,
                        index: IndexState::Fresh,
                        findings: Vec::new(),
                    },
                    manifest: Some(m),
                    compiled: Some(starter_parts::FILES),
                });
            }
            Err(e) => findings.push(format!(
                "the compiled-in starter parts: {e}; the library is not used"
            )),
        }
        let mut paths: Vec<(Tier, PathBuf)> = Vec::new();
        paths.extend(tiers.system.iter().map(|p| (Tier::System, p.clone())));
        paths.push((Tier::Community, tiers.community.clone()));
        paths.extend(tiers.company.iter().map(|p| (Tier::Company, p.clone())));
        paths.push((Tier::User, tiers.user.clone()));
        for (tier, p) in paths {
            if p.as_os_str().is_empty() {
                continue;
            }
            for dir in library_dirs(&p) {
                match open_manifest(&dir, &limits) {
                    Ok(m) => {
                        // A directory of the starter parts (the installed copy, or a writable one that the
                        // generator writes) replaces the compiled-in library, once.
                        let replaces = m.id == compiled_parts
                            && libs
                                .iter()
                                .any(|l| l.info.id == compiled_parts && l.compiled.is_some());
                        if replaces {
                            libs.retain(|l| l.info.id != compiled_parts);
                        } else if !seen.insert(m.id) {
                            findings.push(format!(
                                "{}: library {} is installed twice; the first one is used",
                                dir.display(),
                                m.id
                            ));
                            continue;
                        }
                        let mut notes = Vec::new();
                        for path in m.files.keys() {
                            if let Err(e) = classify(path) {
                                notes.push(e);
                            }
                        }
                        notes.extend(unlisted_files(&dir, &m));
                        libs.push(Lib {
                            info: LibraryInfo {
                                id: m.id,
                                key: m.key.clone(),
                                name: m.name.clone(),
                                tier,
                                version: m.version.clone(),
                                licence: m.licence.clone(),
                                writable: tier.writable(),
                                path: Some(dir),
                                generation: m.generation,
                                index: IndexState::Fresh,
                                findings: notes,
                            },
                            manifest: Some(m),
                            compiled: None,
                        });
                    }
                    Err(e) => findings.push(format!("{}: {e}; the library is not used", dir.display())),
                }
            }
        }
        Registry {
            tiers,
            libs,
            starter: starter_docs,
            index: Mutex::new(index),
            me: Identity::current(concat!("ElektraWatt ", env!("CARGO_PKG_VERSION"))),
            limits,
            findings,
            held_locks: BTreeSet::new(),
            parsed: Mutex::new(BTreeMap::new()),
        }
    }

    fn index(&self) -> std::sync::MutexGuard<'_, Index> {
        self.index
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Reads raw bytes of `path` from `lib` (from its directory under the loader's link and size checks, or from
    /// its compiled-in table).
    fn read_raw(lib: &Lib, path: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
        match (lib.dir(), lib.compiled) {
            (Some(dir), _) => read_file(dir, path, max_bytes),
            (None, Some(files)) => files
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, text)| text.as_bytes().to_vec())
                .ok_or_else(|| format!("{path}: not compiled in")),
            (None, None) => Err(format!("{path}: the library has no directory")),
        }
    }

    /// Reads one records file of `lib`: checked against the manifest's hash, parsed; the skipped lines as notes. The file
    /// is read and checked every time, but a file parsed once is kept by its hash (every Cable form and part list
    /// parsed every library file again, several times per opening): the same checked bytes give the same records.
    fn load_file(&self, lib: &Lib, path: &str) -> Result<Parsed, String> {
        if lib.manifest.is_none() {
            return Ok((starter_entries(), Vec::new(), Vec::new()));
        }
        let Ok(PathRole::Records(key)) = classify(path) else {
            return Ok((Vec::new(), Vec::new(), Vec::new()));
        };
        let bytes = Self::read_raw(lib, path, self.limits.max_file_bytes)?;
        let Some(expected) = lib
            .manifest
            .as_ref()
            .and_then(|m| m.files.get(path))
            .copied()
            .filter(|h| FileHash::Sha256(*h).matches(&bytes))
        else {
            return Err(format!(
                "{path}: does not match its hash in library.json; skipped"
            ));
        };
        let slot = (lib.info.id, path.to_owned());
        let cache = || {
            self.parsed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some((held, parsed)) = cache().get(&slot)
            && *held == expected
        {
            return Ok((**parsed).clone());
        }
        let (entries, skipped, kept) = parse_records(&bytes, key.kind, lib.info.id, &self.limits)?;
        let parsed: Parsed = (
            entries,
            skipped.into_iter().map(|m| format!("{path}: {m}")).collect(),
            kept,
        );
        cache().insert(slot, (expected, Arc::new(parsed.clone())));
        Ok(parsed)
    }

    /// Reindexes every library (`whole`: from an empty index).
    fn reindex_all(&mut self, whole: bool) -> Result<(), LibraryError> {
        let keep: BTreeSet<Uuid> = self.libs.iter().map(|l| l.info.id).collect();
        {
            let mut index = self.index();
            if whole {
                index.clear()?;
            }
            index.retain(&keep)?;
        }
        // The manufacturers of every library that will be reindexed, so that a part finds a manufacturer of a
        // library indexed after its own.
        let mut todo = Vec::new();
        let mut fresh_libs = Vec::new();
        for (i, lib) in self.libs.iter().enumerate() {
            let state = self.index().state(lib.info.id)?;
            let files = lib.files();
            let fresh = state
                .as_ref()
                .is_some_and(|(g, p, f)| *g == lib.info.generation && *p == lib.index_path() && *f == files);
            if fresh {
                fresh_libs.push(i);
            } else {
                todo.push((i, state));
            }
        }
        for i in fresh_libs {
            self.libs[i].info.index = IndexState::Fresh;
        }
        let mut mfrs: BTreeMap<(Uuid, Uuid), MfrText> = BTreeMap::new();
        for (i, _) in &todo {
            let lib = &self.libs[*i];
            for (key, paths) in lib.shards() {
                if key.kind != Kind::Manufacturer {
                    continue;
                }
                for p in paths {
                    if let Ok((entries, _, _)) = self.load_file(lib, &p) {
                        for e in entries {
                            if let LibDocument::Manufacturer(c) = &e.doc {
                                let name = serde_json::to_value(&c.item.name)
                                    .map(|v| texts(&v))
                                    .unwrap_or_default();
                                let mut aliases: Vec<&str> =
                                    c.item.aliases.iter().map(|a| a.as_str()).collect();
                                aliases.extend(c.item.brands.iter().map(|b| b.as_str()));
                                mfrs.insert(
                                    (lib.info.id, e.item),
                                    MfrText {
                                        key: c.item.key.as_str().to_owned(),
                                        name,
                                        aliases: aliases.join(" "),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        for (i, state) in todo {
            self.reindex_lib(i, state, &mfrs)?;
        }
        Ok(())
    }

    /// Reindexes library `i` from the index's state `state` (`None`: not indexed).
    fn reindex_lib(
        &mut self,
        i: usize,
        state: Option<LibState>,
        mfrs: &BTreeMap<(Uuid, Uuid), MfrText>,
    ) -> Result<(), LibraryError> {
        let lib = &self.libs[i];
        let files = lib.files();
        let path = lib.index_path();
        let whole = state.as_ref().is_none_or(|(_, p, _)| *p != path);
        let old = match (&state, whole) {
            (Some((_, _, f)), false) => f.clone(),
            _ => BTreeMap::new(),
        };
        let removed: Vec<String> = old
            .iter()
            .filter(|(p, h)| files.get(*p) != Some(*h))
            .map(|(p, _)| p.clone())
            .collect();
        let mut tracked = files.clone();
        let mut added = Vec::new();
        let mut notes = Vec::new();
        for (p, h) in &files {
            if old.get(p) == Some(h) {
                continue;
            }
            let records = lib.manifest.is_none() || matches!(classify(p), Ok(PathRole::Records(_)));
            if !records {
                continue;
            }
            match self.load_file(lib, p) {
                Ok((entries, skipped, _)) => {
                    notes.extend(skipped);
                    added.push((p.clone(), entries));
                }
                Err(m) => {
                    notes.push(m);
                    // Retried at the next open.
                    tracked.insert(p.clone(), [0; 32]);
                }
            }
        }
        let id = lib.info.id;
        let generation = lib.info.generation;
        let lookup = |tx: &Transaction<'_>, l: Uuid, item: Uuid| {
            mfrs.get(&(l, item))
                .cloned()
                .or_else(|| Index::manufacturer(tx, l, item))
        };
        let result = self
            .index()
            .reindex(id, whole, &(generation, path, tracked), &removed, &added, &lookup);
        match result {
            Ok(more) => {
                notes.extend(more);
                let lib = &mut self.libs[i];
                lib.info.index = IndexState::Rebuilt;
                lib.info.findings.extend(notes);
                Ok(())
            }
            Err(e) => {
                self.libs[i].info.index = IndexState::Failed(e.to_string());
                Err(e)
            }
        }
    }

    /// The installed libraries in tier order, the compiled-in starter first.
    pub fn libraries(&self) -> Vec<LibraryInfo> {
        self.libs.iter().map(|l| l.info.clone()).collect()
    }

    /// The name a person reads for library `id` ([`LibraryInfo::display_name`]); `None` when it is not among this
    /// registry's libraries.
    pub fn library_name(&self, id: Uuid) -> Option<String> {
        self.libs
            .iter()
            .find(|l| l.info.id == id)
            .map(|l| l.info.display_name())
    }

    /// The tiers this registry was opened on.
    pub fn tiers(&self) -> &LibraryTiers {
        &self.tiers
    }

    /// The tiers' cache directory; `None` for a registry of the compiled-in libraries alone.
    pub fn cache_dir(&self) -> Option<&Path> {
        Some(self.tiers.cache.as_path()).filter(|p| !p.as_os_str().is_empty())
    }

    /// Libraries that could not be used, with the reason.
    pub fn findings(&self) -> &[String] {
        &self.findings
    }

    /// The index file; `None` for an index in memory. It is always under the tiers' cache directory (IX-4).
    pub fn index_path(&self) -> Option<PathBuf> {
        self.index().path().map(Path::to_path_buf)
    }

    /// The number of indexed parts and other items.
    pub fn index_counts(&self) -> Result<(u64, u64), LibraryError> {
        self.index().counts()
    }

    fn lib(&self, id: Uuid) -> Option<&Lib> {
        self.libs.iter().find(|l| l.info.id == id)
    }

    fn tier_of(&self, id: Uuid) -> Option<Tier> {
        self.lib(id).map(|l| l.info.tier)
    }

    /// The libraries `library`'s manifest names in `depends` (`[{library, version_req}]`), by ID in the order written;
    /// entries without a readable `library` UUID are left out. Empty for a compiled-in library or one that is not
    /// installed.
    pub fn depends(&self, library: Uuid) -> Vec<Uuid> {
        self.lib(library)
            .and_then(|l| l.manifest.as_ref())
            .map(|m| {
                m.depends
                    .iter()
                    .filter_map(|d| d.get("library")?.as_str()?.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The document of `r` in its library, with copy metadata, if the library holds the item at a version the
    /// reference accepts.
    pub fn resolve(&self, r: &LibRef) -> Result<LibDocument, LibraryError> {
        self.resolve_parts(r.library.as_uuid(), r.item.as_uuid(), &r.version_req)
    }

    fn resolve_parts(&self, library: Uuid, item: Uuid, req: &str) -> Result<LibDocument, LibraryError> {
        let lib = self.lib(library).ok_or(LibraryError::NotFound)?;
        let doc = if lib.manifest.is_none() {
            self.starter.get(&item).cloned()
        } else {
            let mut found = None;
            let kinds = crate::record::kind_dirs().into_iter().map(|(_, k)| k);
            for kind in kinds.chain([Kind::Manufacturer]) {
                for p in lib.shard_files(ShardKey::of(kind, item)) {
                    let (entries, _, _) = self
                        .load_file(lib, p)
                        .map_err(|m| LibraryError::Format(FormatError::Damaged(m)))?;
                    if let Some(e) = entries.into_iter().find(|e| e.item == item) {
                        found = Some(e.doc);
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            found
        };
        let doc = doc.ok_or(LibraryError::NotFound)?;
        let (_, _, version) = identity(&doc).ok_or(LibraryError::NotFound)?;
        if !version_matches(req, &version) {
            return Err(LibraryError::NotFound);
        }
        Ok(doc)
    }

    /// The document of `r` and everything it pulls in (doc 05 §13.2), the item first, then FnDefs, symbols, parts,
    /// forms, manufacturers and macros, each by item ID. A reference that an installed library does not resolve is
    /// [`LibraryError::NotFound`]: a closure is complete or none; a reference into a library that is not installed (a
    /// project's own) is left out, and the part that makes it says what it lacks.
    pub fn closure(&self, r: &LibRef) -> Result<Vec<LibDocument>, LibraryError> {
        let first = self.resolve(r)?;
        let start = (r.library.as_uuid(), r.item.as_uuid());
        let mut seen: BTreeSet<(Uuid, Uuid)> = BTreeSet::from([start]);
        let mut queue: Vec<(Uuid, Uuid, String)> = closure_refs(&first);
        let mut rest: Vec<LibDocument> = Vec::new();
        while let Some((l, i, req)) = queue.pop() {
            if !seen.insert((l, i)) {
                continue;
            }
            // A reference into a library this registry does not have (a project's own, named by a part kept before its
            // closure was kept with it) is no part of the closure: the part is still offered, and says what it lacks.
            if self.lib(l).is_none() {
                continue;
            }
            let doc = self.resolve_parts(l, i, &req)?;
            queue.extend(closure_refs(&doc));
            rest.push(doc);
        }
        rest.sort_by_key(|d| {
            let (l, i, _) = identity(d).unwrap_or_default();
            (closure_rank(d), i, l)
        });
        let mut out = vec![first];
        out.extend(rest);
        Ok(out)
    }

    /// Every document of `kind` that library `library` holds, with copy metadata, by item ID; empty for a library
    /// that is not installed. Records files that cannot be read are skipped, as the reader skips them.
    pub fn documents(&self, library: Uuid, kind: Kind) -> Vec<LibDocument> {
        let Some(lib) = self.lib(library) else {
            return Vec::new();
        };
        let mut out: BTreeMap<Uuid, LibDocument> = BTreeMap::new();
        if lib.manifest.is_none() {
            out.extend(
                self.starter
                    .iter()
                    .filter(|(_, d)| d.kind() == Some(kind))
                    .map(|(i, d)| (*i, d.clone())),
            );
        } else {
            for (key, paths) in lib.shards() {
                if key.kind != kind {
                    continue;
                }
                for p in paths {
                    if let Ok((entries, _, _)) = self.load_file(lib, &p) {
                        out.extend(entries.into_iter().map(|e| (e.item, e.doc)));
                    }
                }
            }
        }
        out.into_values().collect()
    }

    /// The part search over every installed library; an index error gives no hits.
    pub fn search(&self, q: &PartQuery) -> Vec<PartHit> {
        self.try_search(q).unwrap_or_default()
    }

    /// [`Registry::search`] with the index error.
    pub fn try_search(&self, q: &PartQuery) -> Result<Vec<PartHit>, LibraryError> {
        let tier_of = |id: Uuid| self.tier_of(id);
        self.index().search_parts(q, &tier_of)
    }

    /// The search over symbols, FnDefs, forms, macros and manufacturers; an index error gives no hits.
    pub fn search_items(&self, q: &ItemQuery) -> Vec<ItemHit> {
        let tier_of = |id: Uuid| self.tier_of(id);
        self.index().search_items(q, &tier_of).unwrap_or_default()
    }

    /// Rebuilds the whole index from the libraries.
    pub fn rebuild_index(&mut self) -> Result<(), LibraryError> {
        for l in &mut self.libs {
            l.info.findings.clear();
        }
        self.reindex_all(true)
    }

    /// Takes over the stale lock of a writable library after the user confirmed it (doc 05 §7.4): the lock is then
    /// this registry's until its next [`Registry::write`] ends (or the registry is dropped).
    pub fn take_over_stale(&mut self, library: Uuid) -> Result<(), LibraryError> {
        let lib = self.lib(library).ok_or(LibraryError::NotFound)?;
        if !lib.info.writable {
            return Err(LibraryError::ReadOnly);
        }
        let dir = lib.dir().ok_or(LibraryError::ReadOnly)?.to_path_buf();
        lock::take_over(&dir, &self.me, &LockPolicy::default())?;
        self.held_locks.insert(dir);
        Ok(())
    }

    /// Reads a content-addressed part document (`assets/<sha256>.pdf|png|jpg`) by its SHA-256 from any installed
    /// library in tier order, checking the manifest entry, the file's actual SHA-256 bytes, and the sniffed content
    /// (`ew_schema::sniff`) against the path's format. If an earlier library names the hash but cannot provide a
    /// valid file (for instance a disconnected company share), reading continues to the next installed library and
    /// fails only when none yields the file.
    ///
    /// # Errors
    ///
    /// - [`LibraryError::NotFound`] when no installed library lists a document file for `sha256`.
    /// - [`LibraryError::Format`] (`FormatError::Damaged`) when every library naming `sha256` fails to provide a
    ///   readable, hash-matching PDF, PNG or JPEG matching its path extension.
    pub fn document(&self, sha256: &Sha256) -> Result<(AssetFormat, Vec<u8>), LibraryError> {
        let mut last_error: Option<LibraryError> = None;
        for lib in &self.libs {
            let Some(manifest) = &lib.manifest else {
                continue;
            };
            let found = manifest.files.iter().find_map(|(path, hash)| {
                let (path_sha, format) = asset_path(path)?;
                (path_sha == *sha256 && format.is_document()).then_some((path.as_str(), *hash, format))
            });
            let Some((path, manifest_hash, format)) = found else {
                continue;
            };
            if manifest_hash != sha256.0 {
                last_error = Some(LibraryError::Format(FormatError::Damaged(format!(
                    "{path}: its hash in library.json does not match its file name ({sha256})"
                ))));
                continue;
            }
            let bytes = match Self::read_raw(lib, path, format.max_bytes() as u64) {
                Ok(bytes) => bytes,
                Err(m) => {
                    last_error = Some(LibraryError::Format(FormatError::Damaged(m)));
                    continue;
                }
            };
            if !FileHash::Sha256(sha256.0).matches(&bytes) {
                last_error = Some(LibraryError::Format(FormatError::Damaged(format!(
                    "{path}: file bytes do not match its SHA-256 hash ({sha256})"
                ))));
                continue;
            }
            match ew_schema::sniff(&bytes) {
                Ok((sniffed, _)) if sniffed == format && sniffed.is_document() => {
                    return Ok((sniffed, bytes));
                }
                Ok((sniffed, _)) => {
                    last_error = Some(LibraryError::Format(FormatError::Damaged(format!(
                        "{path}: file content is {}, not {}",
                        sniffed.name(),
                        format.name()
                    ))));
                }
                Err(err) => {
                    last_error = Some(LibraryError::Format(FormatError::Damaged(format!(
                        "{path}: file content is not a valid {} document ({err})",
                        format.name()
                    ))));
                }
            }
        }
        Err(last_error.unwrap_or(LibraryError::NotFound))
    }

    /// The length in bytes of the document file `sha256` in the first installed library that holds it, without reading
    /// it (what a part's sheet writes beside it); `None` where no library on this computer has it.
    pub fn document_len(&self, sha256: &Sha256) -> Option<u64> {
        self.libs.iter().find_map(|lib| {
            let path = lib.manifest.as_ref()?.files.keys().find(|path| {
                asset_path(path).is_some_and(|(sha, format)| sha == *sha256 && format.is_document())
            })?;
            std::fs::metadata(lib.dir()?.join(path)).ok().map(|m| m.len())
        })
    }

    /// Writes documents into a writable library without new file payloads: any document file named by a part that
    /// the target library lacks is fetched from any installed library. See [`Registry::write_with_files`].
    pub fn write(&mut self, library: Uuid, docs: &[LibDocument]) -> Result<WriteReport, LibraryError> {
        self.write_with_files(library, docs, &[])
    }

    /// Writes documents and any accompanying part document files into a writable library: under the library's lock,
    /// new asset files (`assets/<sha256>.<ext>`) first, then every changed shard as a new file, then `library.json`
    /// with the next generation, last; after the manifest commits, replaced shards, document files no record line
    /// names any more, and leftovers of an interrupted write are removed.
    ///
    /// Every file in `files` is checked by content (PDF, PNG or JPEG) and byte limit (64 MiB for PDF, 16 MiB for
    /// PNG/JPEG) before anything is locked or written. A document file named by a part that the target library lacks
    /// is taken from `files`, else fetched from any installed library ([`Registry::document`]).
    ///
    /// Each document's `library_id` must be the library's; its copy ID and hash are recomputed. A document of other
    /// content under a version the library holds is [`LibraryError::Immutable`], one under a version older than the
    /// one held [`LibraryError::Downgrade`], and nothing is written. Lines of a rewritten shard that this reader
    /// cannot type are kept as they are; such a line for an item being written refuses the write
    /// ([`LibraryError::Format`]), as it may be a newer record this reader would lose.
    pub fn write_with_files(
        &mut self,
        library: Uuid,
        docs: &[LibDocument],
        files: &[DocumentFile<'_>],
    ) -> Result<WriteReport, LibraryError> {
        let (i, dir) = self.writable(library)?;
        // Validate every provided document file before anything is locked or written.
        let mut provided: BTreeMap<Sha256, (AssetRef, &[u8])> = BTreeMap::new();
        for file in files {
            let asset = check_document(file.name, file.bytes).map_err(LibraryError::Document)?;
            provided.insert(asset.sha256, (asset, file.bytes));
        }
        // The new lines by shard and the document assets they name, checked before anything is locked or read.
        let mut incoming: Incoming = BTreeMap::new();
        let mut needed_assets: BTreeMap<Sha256, AssetRef> = BTreeMap::new();
        for doc in docs {
            let kind = doc.kind().ok_or(LibraryError::Format(FormatError::UnknownKind))?;
            let (lib_id, item, version) =
                identity(doc).ok_or(LibraryError::Format(FormatError::NoIdentity))?;
            if lib_id != library {
                return Err(LibraryError::Format(FormatError::OtherLibrary {
                    item,
                    names: lib_id,
                    library,
                }));
            }
            doc.validate().map_err(|error| {
                LibraryError::Format(FormatError::Invalid {
                    item,
                    error: Box::new(error),
                })
            })?;
            if let LibDocument::Part(copy) = doc {
                for part_doc in &copy.item.documents {
                    if let Some(asset) = part_doc.file {
                        if !asset.format.is_document() {
                            return Err(LibraryError::Document(DocumentError::UnsupportedFormat {
                                name: part_doc.title.clone(),
                            }));
                        }
                        if let Some(prev) = needed_assets.get(&asset.sha256)
                            && prev.format != asset.format
                        {
                            return Err(LibraryError::Format(FormatError::Damaged(format!(
                                "{}: format {} disagrees with {} for {}",
                                part_doc.title,
                                asset.format.name(),
                                prev.format.name(),
                                asset.sha256
                            ))));
                        }
                        needed_assets.insert(asset.sha256, asset);
                    }
                }
            }
            let line = record_line(doc).map_err(|m| LibraryError::Format(FormatError::Record(m)))?;
            let shard = incoming.entry(ShardKey::of(kind, item)).or_default();
            if shard.insert(item, Some((version, line))).is_some() {
                return Err(LibraryError::Format(FormatError::Twice(item)));
            }
        }
        self.write_lines(i, &dir, incoming, &provided, &needed_assets)
    }

    /// Takes items of kind `kind` out of a writable library, all or nothing, as [`Registry::write`] writes: under the
    /// library's lock each shard that held one as a new file without it, then `library.json` with the next
    /// generation, last; any document file that no record line names any more is removed after the manifest commits.
    /// An item the library does not hold is not in the report's `deleted`; a line of one that this reader cannot
    /// type refuses the removal ([`LibraryError::Format`]), as it may be a newer record.
    pub fn remove(&mut self, library: Uuid, kind: Kind, items: &[Uuid]) -> Result<WriteReport, LibraryError> {
        let (i, dir) = self.writable(library)?;
        let mut incoming: Incoming = BTreeMap::new();
        for item in items {
            incoming
                .entry(ShardKey::of(kind, *item))
                .or_default()
                .insert(*item, None);
        }
        self.write_lines(i, &dir, incoming, &BTreeMap::new(), &BTreeMap::new())
    }

    /// The index and the directory of writable library `library`.
    fn writable(&self, library: Uuid) -> Result<(usize, PathBuf), LibraryError> {
        let i = self
            .libs
            .iter()
            .position(|l| l.info.id == library)
            .ok_or(LibraryError::NotFound)?;
        if !self.libs[i].info.writable {
            return Err(LibraryError::ReadOnly);
        }
        let dir = self.libs[i].dir().ok_or(LibraryError::ReadOnly)?.to_path_buf();
        Ok((i, dir))
    }

    /// [`Registry::write_with_files`]'s and [`Registry::remove`]'s step under the library's lock.
    fn write_lines(
        &mut self,
        i: usize,
        dir: &Path,
        incoming: Incoming,
        provided: &BTreeMap<Sha256, (AssetRef, &[u8])>,
        needed_assets: &BTreeMap<Sha256, AssetRef>,
    ) -> Result<WriteReport, LibraryError> {
        let dir = dir.to_path_buf();
        lock::acquire(&dir, &self.me, &LockPolicy::default())?;
        self.held_locks.insert(dir.clone());
        let result = self.write_locked(i, &dir, incoming, provided, needed_assets);
        let _ = lock::release(&dir, &self.me);
        self.held_locks.remove(&dir);
        result
    }

    fn write_locked(
        &mut self,
        i: usize,
        dir: &Path,
        incoming: Incoming,
        provided: &BTreeMap<Sha256, (AssetRef, &[u8])>,
        needed_assets: &BTreeMap<Sha256, AssetRef>,
    ) -> Result<WriteReport, LibraryError> {
        // The manifest on disk now, not the one of the open: another writer may have written since.
        let base =
            open_manifest(dir, &self.limits).map_err(|m| LibraryError::Format(FormatError::Manifest(m)))?;
        if base.id != self.libs[i].info.id {
            return Err(LibraryError::Format(FormatError::ManifestOtherLibrary));
        }
        self.libs[i].manifest = Some(base.clone());
        let shards = self.libs[i].shards();
        let mut report = WriteReport {
            generation: base.generation,
            ..WriteReport::default()
        };
        let generation = base.generation + 1;
        let mut new_shard_files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut replaced: Vec<String> = Vec::new();
        let mut lost_hashes: BTreeSet<Sha256> = BTreeSet::new();
        for (key, items) in &incoming {
            let mut lines: BTreeMap<Uuid, (String, String)> = BTreeMap::new();
            let mut kept: Vec<String> = Vec::new();
            for p in shards.get(key).into_iter().flatten() {
                let (entries, _, raw) = self
                    .load_file(&self.libs[i], p)
                    .map_err(|m| LibraryError::Format(FormatError::Shard(m)))?;
                for e in entries {
                    lines.insert(e.item, (e.version, e.line));
                }
                kept.extend(raw);
            }
            if let Some(line) = kept.iter().find(|l| items.contains_key(&kept_line_id(l))) {
                return Err(LibraryError::Format(FormatError::Untyped(kept_line_id(line))));
            }
            let mut changed = false;
            for (item, change) in items {
                // An item taken out (`Registry::remove`).
                let Some((version, line)) = change else {
                    if let Some((_, old_line)) = lines.remove(item) {
                        if key.kind == Kind::Part {
                            sha256_mentions(old_line.as_bytes(), &mut lost_hashes);
                        }
                        report.deleted.push(*item);
                        changed = true;
                    }
                    continue;
                };
                match lines.get(item) {
                    Some((v, l)) if v == version && l == line => report.unchanged.push(*item),
                    Some((v, _)) if v == version => {
                        return Err(LibraryError::Immutable {
                            item: *item,
                            version: version.clone(),
                        });
                    }
                    Some((v, _))
                        if matches!(
                            version_order(version, v),
                            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                        ) =>
                    {
                        return Err(LibraryError::Downgrade {
                            item: *item,
                            version: version.clone(),
                            held: v.clone(),
                        });
                    }
                    Some((_, old_line)) => {
                        if key.kind == Kind::Part {
                            let mut old_mentions = BTreeSet::new();
                            let mut new_mentions = BTreeSet::new();
                            sha256_mentions(old_line.as_bytes(), &mut old_mentions);
                            sha256_mentions(line.as_bytes(), &mut new_mentions);
                            for h in old_mentions.difference(&new_mentions) {
                                lost_hashes.insert(*h);
                            }
                        }
                        report.updated.push(*item);
                        changed = true;
                    }
                    None => {
                        report.added.push(*item);
                        changed = true;
                    }
                }
                lines.insert(*item, (version.clone(), line.clone()));
            }
            if changed {
                let mut all: Vec<(Uuid, String)> = lines.into_iter().map(|(id, (_, l))| (id, l)).collect();
                all.extend(kept.into_iter().map(|l| (kept_line_id(&l), l)));
                let bytes = records_file(all.iter().map(|(id, l)| (*id, l.as_str())));
                new_shard_files.push((key.file(generation), bytes));
                replaced.extend(shards.get(key).into_iter().flatten().cloned());
            }
        }
        for v in [
            &mut report.added,
            &mut report.updated,
            &mut report.unchanged,
            &mut report.deleted,
        ] {
            v.sort();
        }
        // Resolve every document asset named by incoming parts that the target library lacks: first from `provided`,
        // else from any installed library (`Registry::document`).
        let mut new_asset_files: BTreeMap<String, Cow<'_, [u8]>> = BTreeMap::new();
        for (sha, asset_ref) in needed_assets {
            let rel = asset_ref.path();
            if base.files.get(&rel) == Some(&sha.0) {
                continue;
            }
            if let Some((prov_ref, bytes)) = provided.get(sha) {
                if prov_ref.format != asset_ref.format {
                    return Err(LibraryError::Format(FormatError::Damaged(format!(
                        "{rel}: file content is {}, not {}",
                        prov_ref.format.name(),
                        asset_ref.format.name()
                    ))));
                }
                new_asset_files.insert(rel, Cow::Borrowed(*bytes));
            } else {
                match self.document(sha) {
                    Ok((fmt, bytes)) => {
                        if fmt != asset_ref.format {
                            return Err(LibraryError::Format(FormatError::Damaged(format!(
                                "{rel}: installed copy is {}, not {}",
                                fmt.name(),
                                asset_ref.format.name()
                            ))));
                        }
                        new_asset_files.insert(rel, Cow::Owned(bytes));
                    }
                    Err(LibraryError::NotFound) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        // Only when a changed or deleted part line lost a hash do we scan the library's record shards to drop
        // document files that no remaining line mentions.
        let mut dropped_assets: Vec<String> = Vec::new();
        if !lost_hashes.is_empty() {
            let candidates: Vec<(String, Sha256)> = base
                .files
                .keys()
                .filter_map(|path| {
                    let (sha, fmt) = asset_path(path)?;
                    (fmt.is_document() && lost_hashes.contains(&sha) && !new_asset_files.contains_key(path))
                        .then(|| (path.clone(), sha))
                })
                .collect();
            if !candidates.is_empty() {
                let mut mentioned: BTreeSet<Sha256> = BTreeSet::new();
                for (_, bytes) in &new_shard_files {
                    sha256_mentions(bytes, &mut mentioned);
                }
                let mut scan_ok = true;
                for (path, hash) in &base.files {
                    if replaced.contains(path) || !matches!(classify(path), Ok(PathRole::Records(_))) {
                        continue;
                    }
                    match read_file(dir, path, self.limits.max_file_bytes) {
                        Ok(bytes) if FileHash::Sha256(*hash).matches(&bytes) => {
                            sha256_mentions(&bytes, &mut mentioned);
                        }
                        _ => {
                            // Conservatively keep assets if an untouched shard cannot be read or fails its hash.
                            scan_ok = false;
                            break;
                        }
                    }
                }
                if scan_ok {
                    for (path, sha) in candidates {
                        if !mentioned.contains(&sha) {
                            dropped_assets.push(path);
                        }
                    }
                }
            }
        }
        if new_shard_files.is_empty() && new_asset_files.is_empty() && dropped_assets.is_empty() {
            return Ok(report);
        }
        // Crash-safe write order:
        // 1. New content-addressed asset files (`assets/<sha256>.<ext>`), atomically replaced.
        // 2. New generation-stamped record shards (`parts/<xx>.<g+1>.jsonl`, etc.), atomically replaced.
        // 3. `library.json` staged, synced and atomically renamed last (the single commit point).
        // 4. Unreferenced shards, dropped document files and crash leftovers removed only after commit.
        for (path, bytes) in &new_asset_files {
            let full = join(dir, path);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            write_replacing(&full, bytes).map_err(io)?;
            report.written.push(path.clone());
        }
        for (path, bytes) in &new_shard_files {
            let full = join(dir, path);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            write_replacing(&full, bytes).map_err(io)?;
            report.written.push(path.clone());
        }
        let mut manifest = base.clone();
        manifest.generation = generation;
        for p in &replaced {
            manifest.files.remove(p);
        }
        for p in &dropped_assets {
            manifest.files.remove(p);
        }
        for (path, bytes) in &new_asset_files {
            manifest.files.insert(path.clone(), ew_format::sha256(bytes));
        }
        for (path, bytes) in &new_shard_files {
            manifest.files.insert(path.clone(), ew_format::sha256(bytes));
        }
        let manifest_path = dir.join(MANIFEST);
        let staged = Staged::write(
            temp_beside(&manifest_path),
            &manifest_path,
            manifest.to_text().as_bytes(),
            &std::fs::OpenOptions::new(),
        )
        .map_err(io)?;
        staged.commit().map_err(io)?;
        report.generation = generation;
        report.written.push(MANIFEST.to_owned());
        // The commit point is behind us: what the new manifest does not name goes.
        report.removed = self.remove_unreferenced(dir, &base, &manifest);
        let lib = &mut self.libs[i];
        lib.info.generation = generation;
        lib.manifest = Some(manifest);
        // The write has committed: an index failure is reported with it, not as the write's error.
        let state = self.index().state(self.libs[i].info.id);
        if let Err(e) = state.and_then(|state| self.reindex_lib(i, state, &BTreeMap::new())) {
            report.index_error = Some(e.to_string());
        }
        Ok(report)
    }

    /// Removes the files `old` named and `new` does not, and the records, unreferenced document files and temporary
    /// files no manifest names (an interrupted write's leftovers); never another file.
    fn remove_unreferenced(&self, dir: &Path, old: &LibManifest, new: &LibManifest) -> Vec<String> {
        let mut gone: BTreeSet<String> = old
            .files
            .keys()
            .filter(|p| !new.files.contains_key(*p))
            .cloned()
            .collect();
        let mut scan = |rel_dir: Option<&str>| {
            let at = rel_dir.map_or_else(|| dir.to_path_buf(), |d| dir.join(d));
            let Ok(entries) = std::fs::read_dir(&at) else {
                return;
            };
            for e in entries.flatten() {
                if !e.file_type().is_ok_and(|t| t.is_file()) {
                    continue;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                let rel = rel_dir.map_or_else(|| name.clone(), |d| format!("{d}/{name}"));
                let leftover = name.contains(".tmp-")
                    || matches!(classify(&rel), Ok(PathRole::Records(_)))
                    || asset_path(&rel).is_some_and(|(_, fmt)| fmt.is_document());
                if leftover && !new.files.contains_key(&rel) && rel != MANIFEST {
                    gone.insert(rel);
                }
            }
        };
        scan(None);
        for (d, _) in crate::record::kind_dirs() {
            scan(Some(d));
        }
        scan(Some(ASSETS_DIR));
        let mut removed = Vec::new();
        for rel in gone {
            if classify(&rel).is_ok() && std::fs::remove_file(join(dir, &rel)).is_ok() {
                removed.push(rel);
            }
        }
        let _ = std::fs::remove_dir(dir.join(ASSETS_DIR));
        removed
    }

    /// Creates an empty library in `dir` (which must not exist or be empty) with a new ID, at generation 1, and adds
    /// it to the registry when `dir` lies in the user tier or a company path. Refused inside a read-only tier. A library
    /// a session makes takes its ID from the session's source ([`Registry::create_as`]).
    pub fn create(&mut self, dir: &Path, key: &str, name: &str, licence: &str) -> Result<Uuid, LibraryError> {
        // mint: a library made beside any session (`ew library new`, `ew symbol`): no session record holds its ID.
        self.create_as(dir, ew_ids::Id::<()>::new_v7().as_uuid(), key, name, licence)
    }

    /// [`Registry::create`] under the ID `id`.
    pub fn create_as(
        &mut self,
        dir: &Path,
        id: Uuid,
        key: &str,
        name: &str,
        licence: &str,
    ) -> Result<Uuid, LibraryError> {
        let read_only = self.tiers.system.iter().any(|p| under(dir, p))
            || (!self.tiers.community.as_os_str().is_empty() && under(dir, &self.tiers.community));
        if read_only {
            return Err(LibraryError::ReadOnly);
        }
        let key_ok = !key.is_empty()
            && key.len() <= 64
            && key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
        if !key_ok {
            return Err(LibraryError::Format(FormatError::Key(key.to_owned())));
        }
        if name.trim().is_empty() || licence.trim().is_empty() {
            return Err(LibraryError::Format(FormatError::NameLicence));
        }
        if dir.exists() && std::fs::read_dir(dir).map_err(io)?.next().is_some() {
            return Err(LibraryError::Format(FormatError::NotEmpty(dir.to_path_buf())));
        }
        std::fs::create_dir_all(dir).map_err(io)?;
        let manifest = LibManifest::new(id, key, name.trim(), licence.trim());
        write_replacing(&dir.join(MANIFEST), manifest.to_text().as_bytes()).map_err(io)?;
        let tier = if !self.tiers.user.as_os_str().is_empty() && under(dir, &self.tiers.user) {
            Some(Tier::User)
        } else if self.tiers.company.iter().any(|p| under(dir, p)) {
            Some(Tier::Company)
        } else {
            None
        };
        if let Some(tier) = tier {
            self.libs.push(Lib {
                info: LibraryInfo {
                    id,
                    key: key.to_owned(),
                    name: manifest.name.clone(),
                    tier,
                    version: manifest.version.clone(),
                    licence: manifest.licence.clone(),
                    writable: true,
                    path: Some(dir.to_path_buf()),
                    generation: manifest.generation,
                    index: IndexState::Fresh,
                    findings: Vec::new(),
                },
                manifest: Some(manifest),
                compiled: None,
            });
            let i = self.libs.len() - 1;
            let state = self.index().state(id)?;
            self.reindex_lib(i, state, &BTreeMap::new())?;
        }
        Ok(id)
    }
}

/// The item ID a kept (untyped) line names, for its place in the shard; the nil ID when it names none.
fn kept_line_id(line: &str) -> Uuid {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|v| v.get("id")?.as_str().and_then(|s| Uuid::try_parse(s).ok()))
        .unwrap_or_else(Uuid::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library is named by its name, else its key, else its folder: never by its identifier.
    #[test]
    fn a_library_without_a_name_is_called_by_its_key_then_its_folder() {
        let mut info = LibraryInfo {
            id: Uuid::nil(),
            key: "own-parts".into(),
            name: "  ".into(),
            tier: Tier::User,
            version: "0.1.0".into(),
            licence: "CC0-1.0".into(),
            writable: true,
            path: Some(PathBuf::from("libs").join("shop.ewlib")),
            generation: 1,
            index: IndexState::Fresh,
            findings: Vec::new(),
        };
        assert_eq!(info.display_name(), "own-parts");
        info.key.clear();
        assert_eq!(info.display_name(), "shop.ewlib");
        info.name = "Shop parts".into();
        assert_eq!(info.display_name(), "Shop parts");
    }

    #[test]
    fn versions_order_as_semver() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        for (a, b, o) in [
            ("1.0.0", "2.0.0", Some(Less)),
            ("1.10.0", "1.9.0", Some(Greater)),
            ("1.0.0", "1.0.0+build", Some(Equal)),
            ("1.0.0-beta", "1.0.0", Some(Less)),
            ("1.0.0-alpha.2", "1.0.0-alpha.10", Some(Less)),
            ("1.0.0-alpha", "1.0.0-alpha.1", Some(Less)),
            ("1.0.0-1", "1.0.0-a", Some(Less)),
            ("1.0", "1.0.0", None),
            ("x", "1.0.0", None),
        ] {
            assert_eq!(version_order(a, b), o, "{a} vs {b}");
        }
    }

    #[test]
    fn version_requirements() {
        for (req, v, ok) in [
            ("*", "1.2.3", true),
            ("", "0.0.1", true),
            ("^1", "1.9.0", true),
            ("^1", "2.0.0", false),
            ("^0.1", "0.1.7", true),
            ("^0.1", "0.2.0", false),
            ("^1.2.3", "1.2.2", false),
            ("^1.2.3", "1.4.0", true),
            ("^0.2.3", "0.2.9", true),
            ("^0.2.3", "0.3.0", false),
            ("^0.0.3", "0.0.4", false),
            ("1.2", "1.3.0", true),
            ("~1.2", "1.2.9", true),
            ("~1.2", "1.3.0", false),
            ("=1.2.3", "1.2.3", true),
            ("=1.2.3", "1.2.4", false),
            ("^x", "1.0.0", false),
            ("^1", "1.0", false),
        ] {
            assert_eq!(version_matches(req, v), ok, "{req} {v}");
        }
    }

    #[test]
    fn kept_lines_sort_by_their_id_else_last() {
        let id = Uuid::from_u128(5);
        assert_eq!(kept_line_id(&format!("{{\"id\":\"{id}\"}}")), id);
        assert_eq!(kept_line_id("not json"), Uuid::max());
    }

    #[test]
    fn open_rebuilds_corrupt_index_while_another_handle_holds_it_open() {
        let root = ew_testdir::Tmp::new("reg-open-rebuild");
        let tiers = LibraryTiers {
            system: vec![root.join("system")],
            community: root.join("data").join("packs"),
            company: vec![root.join("company")],
            user: root.join("data").join("libraries"),
            cache: root.join("cache"),
        };
        let mut reg = Registry::open(&tiers).expect("initial open");
        let lib_dir = tiers.user.join("user-parts.ewlib");
        reg.create(&lib_dir, "user.parts", "My parts", "NOASSERTION")
            .expect("create user library");
        drop(reg);

        // Hold an open handle on the SQLite index (simulating an open Session on Windows that prevents
        // std::fs::remove_file) and inject a trigger that breaks reindex_all on a schema-valid v3 file.
        let index_path = tiers.cache.join(INDEX_FILE);
        let held = rusqlite::Connection::open_with_flags(
            &index_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .expect("hold open index handle");
        held.execute_batch(
            "DELETE FROM library;
             CREATE TRIGGER fail_insert BEFORE INSERT ON library BEGIN SELECT RAISE(ABORT, 'corrupt'); END;",
        )
        .expect("poison index");

        let reopened = Registry::open(&tiers).expect("retry force-rebuilds even while held open");
        assert!(
            reopened.libraries().iter().any(|l| l.key == "user.parts"),
            "user library reindexed after forced rebuild"
        );
        drop(reopened);
        drop(held);
    }

    /// `Lib::shard_files` matches `Lib::shards` across multiple shards and non-record files sharing a shard prefix,
    /// and `Registry::resolve` resolves across shards, two libraries holding the same item ID, read-only and
    /// compiled-in libraries, and shard-generation writes while open.
    #[test]
    fn shard_files_matches_shards_and_resolves_across_libraries_and_writes() {
        use serde_json::json;
        const ZERO: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

        let mut manifest = LibManifest::new(Uuid::from_u128(1), "test.shards", "Test shards", "CC0-1.0");
        for path in [
            "REUSE.toml",
            "assets/ab.svg",
            "manufacturers.bak",
            "manufacturers.jsonl",
            "manufacturers.5.jsonl",
            "manufacturers.notes.jsonl",
            "parts/00.jsonl",
            "parts/00.2.jsonl",
            "parts/3f.1.jsonl",
            "parts/3f.readme.txt",
            "parts/3f.x.jsonl",
            "parts/3f0.jsonl",
            "parts/ff.7.jsonl",
            "symbols/3f.3.jsonl",
        ] {
            manifest.files.insert(path.to_owned(), [0u8; 32]);
        }
        let synthetic = Lib {
            info: LibraryInfo {
                id: manifest.id,
                key: manifest.key.clone(),
                name: manifest.name.clone(),
                tier: Tier::User,
                version: manifest.version.clone(),
                licence: manifest.licence.clone(),
                writable: true,
                path: None,
                generation: manifest.generation,
                index: IndexState::Fresh,
                findings: Vec::new(),
            },
            manifest: Some(manifest),
            compiled: None,
        };
        let all_shards = synthetic.shards();
        for key in all_shards.keys().copied().chain([
            ShardKey {
                kind: Kind::Part,
                shard: Some(0x01),
            },
            ShardKey {
                kind: Kind::Symbol,
                shard: Some(0x00),
            },
        ]) {
            let expected = all_shards.get(&key).cloned().unwrap_or_default();
            let got: Vec<String> = synthetic.shard_files(key).cloned().collect();
            assert_eq!(got, expected, "shard {key:?}");
        }

        let root = ew_testdir::Tmp::new("reg-shard-resolve");
        let tiers = LibraryTiers {
            system: vec![root.join("system")],
            community: root.join("data").join("packs"),
            company: vec![root.join("company")],
            user: root.join("data").join("libraries"),
            cache: root.join("cache"),
        };
        let mut reg = Registry::open(&tiers).expect("open registry");
        let dir_a = tiers.user.join("user-a.ewlib");
        let dir_b = tiers.company[0].join("company-b.ewlib");
        let lib_a = reg
            .create(&dir_a, "user.a", "User A", "CC0-1.0")
            .expect("create user lib");
        let lib_b = reg
            .create(&dir_b, "company.b", "Company B", "CC0-1.0")
            .expect("create company lib");

        let mfr_id = Uuid::from_u128(0x1000_005e);
        let item_00 = Uuid::from_u128(0x2000_0000);
        let item_3f = Uuid::from_u128(0x2000_003f);
        let item_ff = Uuid::from_u128(0x2000_00ff);
        let mk_mfr = |lib: Uuid, name: &str| {
            LibDocument::from_value(json!({
                "$k": "manufacturer", "id": mfr_id.to_string(), "library_id": lib.to_string(),
                "item_id": mfr_id.to_string(), "version": "1.0.0", "sha256": ZERO,
                "key": "ACM", "name": name, "aliases": [],
            }))
            .expect("manufacturer")
        };
        let mk_part = |lib: Uuid, item: Uuid, version: &str, pn: &str| {
            LibDocument::from_value(json!({
                "$k": "part", "id": item.to_string(), "library_id": lib.to_string(),
                "item_id": item.to_string(), "version": version, "sha256": ZERO,
                "meta": {"licence": "CC0-1.0", "status": "released"},
                "kind": "device",
                "manufacturer": {"library": lib.to_string(), "item": mfr_id.to_string(), "version_req": "^1"},
                "part_number": pn,
                "description": pn,
            }))
            .expect("part")
        };
        let mk_ref = |lib: Uuid, item: Uuid, req: &str| -> LibRef {
            serde_json::from_value(json!({
                "library": lib.to_string(), "item": item.to_string(), "version_req": req,
            }))
            .expect("libref")
        };
        let part_number = |doc: LibDocument| match doc {
            LibDocument::Part(p) => p.item.part_number.as_str().to_owned(),
            other => panic!("expected part, got {other:?}"),
        };

        reg.write(
            lib_a,
            &[
                mk_mfr(lib_a, "Acme A"),
                mk_part(lib_a, item_00, "1.0.0", "ACM-0000"),
                mk_part(lib_a, item_3f, "1.0.0", "ACM-003F"),
                mk_part(lib_a, item_ff, "1.0.0", "ACM-00FF"),
            ],
        )
        .expect("write lib_a");
        reg.write(
            lib_b,
            &[
                mk_mfr(lib_b, "Acme B"),
                mk_part(lib_b, item_3f, "1.0.0", "ACM-003F-B"),
            ],
        )
        .expect("write lib_b");

        // Across shards and manufacturers.
        assert_eq!(
            part_number(reg.resolve(&mk_ref(lib_a, item_00, "^1")).expect("00")),
            "ACM-0000"
        );
        assert_eq!(
            part_number(reg.resolve(&mk_ref(lib_a, item_3f, "^1")).expect("3f")),
            "ACM-003F"
        );
        assert_eq!(
            part_number(reg.resolve(&mk_ref(lib_a, item_ff, "^1")).expect("ff")),
            "ACM-00FF"
        );
        assert!(matches!(
            reg.resolve(&mk_ref(lib_a, mfr_id, "^1")).expect("mfr"),
            LibDocument::Manufacturer(m) if serde_json::to_value(&m.item.name).ok() == Some(json!("Acme A"))
        ));
        // Same item ID in two libraries resolves each library's own document.
        assert_eq!(
            part_number(reg.resolve(&mk_ref(lib_b, item_3f, "^1")).expect("3f in b")),
            "ACM-003F-B"
        );

        // A write that advances a shard's generation while open is visible at once.
        reg.write(lib_a, &[mk_part(lib_a, item_3f, "2.0.0", "ACM-003F-V2")])
            .expect("upgrade 3f");
        assert_eq!(
            part_number(reg.resolve(&mk_ref(lib_a, item_3f, "^2")).expect("3f v2")),
            "ACM-003F-V2"
        );
        assert!(matches!(
            reg.resolve(&mk_ref(lib_a, item_3f, "=1.0.0")),
            Err(LibraryError::NotFound)
        ));
        reg.remove(lib_a, Kind::Part, &[item_ff]).expect("remove ff");
        assert!(matches!(
            reg.resolve(&mk_ref(lib_a, item_ff, "*")),
            Err(LibraryError::NotFound)
        ));

        // Compiled-in starter parts and starter libraries.
        let starter_parts_id = crate::starter_parts_library();
        let first_starter = reg
            .documents(starter_parts_id, Kind::Part)
            .into_iter()
            .next()
            .expect("starter parts present");
        let (_, starter_item_id, _) = identity(&first_starter).expect("starter part identity");
        assert!(
            reg.resolve(&mk_ref(starter_parts_id, starter_item_id, "*"))
                .is_ok()
        );

        // Read-only community tier library on disk.
        let ro_tiers = LibraryTiers {
            system: vec![],
            community: tiers.company[0].clone(),
            company: vec![],
            user: root.join("empty-user"),
            cache: root.join("cache-ro"),
        };
        let ro = Registry::open(&ro_tiers).expect("open read-only registry");
        let ro_info = ro
            .libraries()
            .into_iter()
            .find(|l| l.id == lib_b)
            .expect("community library loaded");
        assert!(!ro_info.writable);
        assert_eq!(
            part_number(ro.resolve(&mk_ref(lib_b, item_3f, "^1")).expect("ro resolve")),
            "ACM-003F-B"
        );
    }
}
