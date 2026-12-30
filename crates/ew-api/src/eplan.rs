// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN part data as the front ends reach it (doc 14 §5.2, §5.3; FR-IMP-025 to FR-IMP-028):
//!
//! - **the reader** ([`parts_import`]): an EDZ or a parts XML through the front door into the parts of a target, by
//!   `ew-import-eplan`'s drafts and `ew-import-catalog`'s placer, the function-definition table the user may extend
//!   ([`fndef_map`]), and several files chosen at once as one import ([`FilesRead`]);
//! - **a library** ([`import_into_library`]): the write of [`crate::catalog::import_parts_into_library`], the terms
//!   notice's entry in its report ([`terms_entry`]);
//! - **a project** ([`Session::update_parts_from_import`]): the previewed update of the project's part copies from
//!   the parts a file holds (FR-PRT-014). An import never creates a part in a project; the copies the file
//!   names (by manufacturer and normalised part number) are updated, field by field, through `library.update`.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use ew_format::library_copy_hash;
use ew_ids::{Id, Uuid};
use ew_import_eplan::{IMPORTER_ID, IMPORTER_VERSION};
use ew_schema::{LibCopy, LibDocument, LibRef, Manufacturer, Sha256, starter};

pub use ew_import_eplan::{FndefMap, PartsRead, is_edz};

use crate::catalog::{
    CatalogError, CatalogTarget, Date, ImportError, ImportInput, ImportReport, LibraryImport, Limits,
    PartsImport, ReportEntry, Severity,
};
use crate::import::MapFileError;
use crate::library_ops::{ApiError, UpdatePlan};
use crate::part_store::Word;
use crate::{Session, library};

/// The file of the user's own function-definition rows below the configuration directory's `imports` folder.
pub const FNDEF_MAP_FILE: &str = "fndef-map.toml";

/// The largest `fndef-map.toml` read (a table of a few hundred rows).
const MAX_MAP_BYTES: u64 = 1024 * 1024;

/// What starter function definition `key` is to the import's fluid rules (doc 14 §5.2.1): a mark's
/// ([`ew_schema::FnDef::is_mark`]); else a valve's, a cylinder's or another fluid piece's, by the card of What is it?
/// its category is for ([`ew_derive::part_fields::PneuKind::of_function`]); a valve's with the solenoids and the pilot
/// ports it names, and its variants: the other valve functions of its way and positions.
fn fluid_of(key: &str) -> Option<ew_import_eplan::FluidFn> {
    use ew_derive::part_fields::{PneuKind, solenoids_of};
    use ew_import_eplan::FluidFn;
    use ew_schema::Actuator;
    let pilots = |d: &ew_schema::FnDef| {
        (d.valve_model.iter())
            .flat_map(|m| m.sections.iter())
            .flat_map(|s| s.actuation.iter())
            .filter(|a| matches!(a.actuator, Actuator::Pilot { .. }))
            .count()
    };
    let d = crate::output::starter_fndef_by_key(key)?;
    let c = &d.item.category;
    if d.item.is_mark() {
        return Some(FluidFn::Mark);
    }
    match PneuKind::of_function(c.0.as_str(), c.1.as_str())? {
        PneuKind::Valve => Some(FluidFn::Valve {
            solenoids: solenoids_of(&d.item),
            pilots: pilots(&d.item),
            variants: (crate::output::starter_pinned_fndefs())
                .filter(|(k, v)| *k != key && v.item.contact_kind == d.item.contact_kind)
                .filter(|(_, v)| (&v.item.category.0, &v.item.category.1) == (&c.0, &c.1))
                .map(|(k, v)| (k.to_owned(), solenoids_of(&v.item), pilots(&v.item)))
                .collect(),
        }),
        PneuKind::Cylinder => Some(FluidFn::Cylinder),
        _ => Some(FluidFn::Other),
    }
}

/// The points of starter function definition `key`, in its order (doc 14 §5.2.1 rule 9).
fn points_of(key: &str) -> Vec<ew_import_eplan::PointOf> {
    crate::output::starter_fndef_by_key(key).map_or_else(Vec::new, |d| {
        (d.item.cps.iter())
            .map(|c| (c.designation.as_str().to_owned(), c.potential_role.clone()))
            .collect()
    })
}

/// The table that maps EPLAN's function definitions: the shipped one, and over it the rows of
/// `<config dir>/imports/fndef-map.toml` when that file exists; each with what a starter function definition is to
/// the fluid rules.
///
/// # Errors
///
/// [`MapFileError`]: the file cannot be read, is above 1 MiB or is not a table of rows ([`fndef_map_file`]).
pub fn fndef_map(config_dir: Option<&Path>) -> Result<FndefMap, MapFileError> {
    let shipped = FndefMap::shipped().fluid_by(fluid_of).points_by(points_of);
    let Some(dir) = config_dir else {
        return Ok(shipped);
    };
    let path = dir.join(crate::catalog::MAPS_DIR).join(FNDEF_MAP_FILE);
    match std::fs::metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(shipped),
        _ => fndef_map_file(&path),
    }
}

/// The starter function definition `key` (`v5(starter::LIBRARY, key)`) of `reg`, if it holds one.
fn starter_fndef(reg: &library::Registry, key: &str) -> Option<LibDocument> {
    let library = ew_schema::starter::LIBRARY;
    reg.resolve(&LibRef {
        library: Id::from_uuid(library),
        item: Id::from_uuid(ew_ids::v5::library_item_id(library, key)),
        version_req: "*".to_owned(),
        extra: Default::default(),
    })
    .ok()
}

/// The shipped table with the rows of the file `path` over it (`ew import edz --fndef-map`).
///
/// # Errors
///
/// [`MapFileError`] at its place: the file cannot be read, is above 1 MiB, is not a table of rows or names a
/// function definition the starter library does not hold.
pub fn fndef_map_file(path: &Path) -> Result<FndefMap, MapFileError> {
    let name = path
        .file_name()
        .map_or_else(|| FNDEF_MAP_FILE.to_owned(), |n| n.to_string_lossy().into_owned());
    let unreadable = |_| MapFileError::Unreadable { file: name.clone() };
    let len = std::fs::metadata(path).map_err(unreadable)?.len();
    if len > MAX_MAP_BYTES {
        return Err(MapFileError::TooLarge {
            file: name,
            limit: MAX_MAP_BYTES,
        });
    }
    let text = std::fs::read_to_string(path).map_err(unreadable)?;
    // A pin the map gives a function definition the program does not have would name nothing.
    let reg = library::Registry::starter_only();
    FndefMap::shipped()
        .fluid_by(fluid_of)
        .points_by(points_of)
        .with_user(&text, |key| starter_fndef(&reg, key).is_some())
        .map_err(|error| MapFileError::FndefRows { file: name, error })
}

/// The key of the user's own parts library, which the window writes EDZ and parts XML into.
pub const USER_PARTS_KEY: &str = "user-parts";

/// The user's own parts library ([`USER_PARTS_KEY`]): the writable library of that key, created in the user tier when
/// there is none (licence `NOASSERTION`, FR-PRT-017; every part carries its own terms) under an ID from `ids`, the
/// session's source of new IDs.
///
/// # Errors
///
/// [`CatalogError::Library`] when the library cannot be created.
pub fn user_parts_library(
    reg: &mut library::Registry,
    ids: &crate::SessionIds,
) -> Result<Uuid, CatalogError> {
    if let Some(id) = find_user_parts_library(reg) {
        return Ok(id);
    }
    // Without a user tier (compiled-in libraries only) there is no folder to create it in.
    if reg.tiers().user.as_os_str().is_empty() {
        return Err(CatalogError::Library(library::LibraryError::NotFound));
    }
    let dir = reg.tiers().user.join(format!("{USER_PARTS_KEY}.ewlib"));
    reg.create_as(
        &dir,
        ids.next::<()>().as_uuid(),
        USER_PARTS_KEY,
        "My parts",
        "NOASSERTION",
    )
    .map_err(CatalogError::Library)
}

/// The user's own parts library ([`USER_PARTS_KEY`]), writable, when it exists; [`user_parts_library`] makes it.
pub fn find_user_parts_library(reg: &library::Registry) -> Option<Uuid> {
    reg.libraries()
        .into_iter()
        .find(|l| l.key == USER_PARTS_KEY && l.writable)
        .map(|l| l.id)
}

/// The report entry of the Data Portal terms notice (EW-IMP-201): a front end that showed the notice before an EDZ
/// import adds it to the import's report.
pub fn terms_entry(file: &str) -> ReportEntry {
    ReportEntry::new(
        crate::import::Code::imp(201),
        Severity::Info,
        ew_interop_api::EplanSay::TermsNoticeShown,
    )
    .at(crate::import::SourceLocation {
        file: file.to_owned(),
        ..Default::default()
    })
}

/// The Data Portal terms notice, in English, for the command line (the window has its own, in both languages).
pub const TERMS_NOTICE: &str = "Notice: EPLAN Data Portal terms restrict the data downloaded from the Data Portal to EPLAN products. \
ElektraWatt reads this file from your disk only, never downloads or shares it, and records its source on every part. \
Make sure your terms allow this use; prefer the manufacturer's own download.";

/// Reads `input` (an EDZ, an EPLAN parts XML or a part XML) into the parts of `target`, resolving manufacturers through
/// `master`, each laid over the one the target holds by `lay`. The file's findings and the placer's make one report,
/// whose source is the file as `ew-import-eplan` detected it.
///
/// # Errors
///
/// [`ImportError`] when the file as a whole cannot be read ([`ew_import_eplan::read_parts`]).
pub fn parts_import(
    input: &ImportInput,
    fndefs: &FndefMap,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
    lay: &crate::catalog::Lay<'_>,
) -> Result<PartsImport, ImportError> {
    let read = ew_import_eplan::read_parts(input, fndefs, &target.limits)?;
    Ok(place(source_of(input, read.format), read, master, target, lay))
}

/// The report's source of the file `input`, read as `format`.
fn source_of(input: &ImportInput, format: &str) -> ew_interop_api::SourceInfo {
    ew_interop_api::SourceInfo {
        name: input.name().to_owned(),
        sha256: input.sha256(),
        size: input.bytes().len() as u64,
        format: format.to_owned(),
        format_version: None,
        detail: None,
    }
}

/// The parts of `read` placed into `target`, its findings and the placer's in one report of `source`.
fn place(
    source: ew_interop_api::SourceInfo,
    read: PartsRead,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
    lay: &crate::catalog::Lay<'_>,
) -> PartsImport {
    let file = source.name.clone();
    let mut report = ImportReport::new(IMPORTER_ID, IMPORTER_VERSION, source);
    report.entries = read.entries;
    report.stats.suppressed = read.suppressed;
    let mut placer = ew_import_catalog::Placer::new(report, &file, master, target, lay);
    for draft in &read.drafts {
        placer.place(draft);
    }
    let mut import = placer.finish();
    import.files = read.files;
    // A sensor whose part, as laid, has its electrical piece has nothing left to choose (EW-IMP-210).
    let chosen: Vec<u32> = (import.rows.iter())
        .filter(|r| {
            import.parts.iter().any(|d| match d {
                LibDocument::Part(p) => {
                    Some(p.item_id.as_uuid()) == r.item && crate::part_pieces::has_electrical_piece(&p.item)
                }
                _ => false,
            })
        })
        .map(|r| r.line)
        .collect();
    (import.report.entries).retain(|e| {
        let line = e.location.as_ref().and_then(|l| l.line);
        e.code != crate::import::Code::imp(210) || !line.is_some_and(|l| chosen.contains(&l))
    });
    import
}

/// What several EPLAN parts files chosen at once give (doc 07 §5.9): one import of all their parts, and what each
/// file gave.
#[derive(Debug)]
pub struct FilesRead {
    /// The parts of every file read, placed together: a part two files hold is one row and its repeat.
    pub import: PartsImport,
    /// What each file gave or why it gave nothing, the files not read first.
    pub files: Vec<FileGave>,
}

/// What one of several files chosen at once gave.
#[derive(Clone, Debug)]
pub enum FileGave {
    /// It was not read: the sentence that names it and says why.
    Nothing(crate::Text),
    /// It was read.
    Parts {
        /// Its name.
        name: String,
        /// The line before its first row and the line of its last one: its rows stand between, counted on.
        lines: (u32, u32),
        /// How many parts it holds, and the sentence that says it.
        holds: (usize, crate::Text),
        /// What it leaves out as a whole (a document no part of it names, the files it does not read).
        left_out: Vec<crate::Text>,
    },
}

/// Reads each file of `paths` as [`parts_import`] reads one and places the parts of all of them together. A file that
/// cannot be read is said with why and the others are read; `alone` are the names of the chosen files of another kind,
/// said as not read. `paths` is taken one file at a time, so that a caller can end it between two. The documents'
/// bytes come with the import only where `keep`, for a library to be written.
///
/// # Errors
///
/// [`crate::import::Refusal`] where placing the parts panicked.
pub(crate) fn parts_import_files<'p>(
    paths: impl IntoIterator<Item = &'p PathBuf>,
    alone: &[String],
    fndefs: &FndefMap,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
    lay: &crate::catalog::Lay<'_>,
    keep: bool,
) -> Result<FilesRead, crate::import::Refusal> {
    use ew_checks::rules::imp;
    let mut not_read: Vec<FileGave> = (alone.iter())
        .map(|name| FileGave::Nothing(imp::file_alone_text(name)))
        .collect();
    let mut held = Vec::new();
    // The paths read and not read, to name them by when all are known.
    let mut read_paths = Vec::new();
    let mut failed = Vec::new();
    let mut all = PartsRead {
        format: "",
        drafts: Vec::new(),
        files: Vec::new(),
        entries: Vec::new(),
        suppressed: Default::default(),
    };
    let mut source = None;
    let mut lines = 0;
    for path in paths {
        let (input, mut read) = match read_file(path, fndefs, &target.limits) {
            Ok(r) => r,
            Err(why) => {
                failed.push((path.as_path(), why));
                continue;
            }
        };
        source.get_or_insert_with(|| source_of(&input, read.format));
        read_paths.push(path.as_path());
        let parts = read.drafts.len();
        let left_out = (read.entries.iter())
            .filter(|e| e.code == crate::import::Code::DROPPED_BY_DESIGN)
            .filter(|e| e.location.as_ref().is_none_or(|l| l.line.is_none()))
            .map(|e| imp::import_text(&e.say))
            .collect();
        if is_edz(input.bytes()) {
            read.entries.insert(0, terms_entry(input.name()));
        }
        let before = lines;
        lines = count_on(&mut read, lines);
        held.push(FileGave::Parts {
            name: input.name().to_owned(),
            lines: (before, lines),
            holds: (parts, holds_text(input.name(), parts)),
            left_out,
        });
        all.drafts.append(&mut read.drafts);
        if keep {
            all.files.append(&mut read.files);
        }
        all.entries.append(&mut read.entries);
        for (code, n) in read.suppressed {
            *all.suppressed.entry(code).or_default() += n;
        }
    }
    let source = source.unwrap_or_else(|| ew_interop_api::SourceInfo {
        name: String::new(),
        sha256: [0; 32],
        size: 0,
        format: String::new(),
        format_version: None,
        detail: None,
    });
    // Files of one name are told apart by their folders, those not read too.
    let paths: Vec<&Path> = (read_paths.iter().copied())
        .chain(failed.iter().map(|(path, _)| *path))
        .collect();
    let mut apart = told_apart(&paths);
    let failed_apart = apart.split_off(read_paths.len());
    for (file, apart) in held.iter_mut().zip(apart) {
        if let FileGave::Parts { name, holds, .. } = file
            && *name != apart
        {
            holds.1 = holds_text(&apart, holds.0);
            *name = apart;
        }
    }
    not_read.extend((failed.into_iter().zip(failed_apart)).map(|((_, why), name)| {
        FileGave::Nothing(match why {
            Unread::Why(why) => imp::file_not_read_text(&name, why),
            Unread::Said(said) => said,
        })
    }));
    not_read.append(&mut held);
    let name = source.name.clone();
    let import = crate::import::front_door(&name, &[], &target.limits, None, || {
        Ok(place(source, all, master, target, lay))
    })?;
    Ok(FilesRead {
        import,
        files: not_read,
    })
}

/// The sentence that says the file `name` holds `parts` parts.
fn holds_text(name: &str, parts: usize) -> crate::Text {
    let holds = ew_interop_api::EplanSay::FileHolds {
        file: ew_interop_api::Datum::from_file(name),
        count: parts.into(),
    };
    ew_checks::rules::imp::import_text(&holds.into())
}

/// The names the files at `paths` are told apart by: each its file name, with as many of the folders it is in before it
/// as tell it from another of that name.
fn told_apart(paths: &[&Path]) -> Vec<String> {
    let names: Vec<Vec<String>> = (paths.iter())
        .map(|p| {
            (p.components())
                .filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .collect();
    (names.iter().zip(paths))
        .map(|(mine, path)| {
            let same = |n: usize| {
                let tail = &mine[mine.len() - n..];
                (names.iter().zip(paths)).any(|(other, p)| p != path && other.ends_with(tail))
            };
            let n = (1..mine.len()).find(|n| !same(*n)).unwrap_or(mine.len());
            mine[mine.len() - n..].join("/")
        })
        .collect()
}

/// Whether the file at `path` is an EDZ by its first bytes ([`is_edz`]); one that does not open is none, and its read
/// says why.
pub fn is_edz_file(path: &Path) -> bool {
    let mut head = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(8).read_to_end(&mut head));
    read.is_ok() && is_edz(&head)
}

/// Reads the parts file `path` as an import input within `limits`; an EDZ above [`ew_import_eplan::MAX_EDZ`] is
/// refused before its bytes are read.
///
/// # Errors
///
/// As [`crate::catalog::read_input`].
pub fn read_input(path: &Path, mut limits: Limits) -> Result<ImportInput, CatalogError> {
    if is_edz_file(path) {
        limits.max_input_bytes = limits.max_input_bytes.min(ew_import_eplan::MAX_EDZ);
    }
    crate::catalog::read_input(path, &limits)
}

/// Why a file of several was not read: the words that follow its name, or words that name it themselves.
enum Unread {
    Why(crate::Text),
    Said(crate::Text),
}

/// The file `path` read as one of several, or why it was not.
fn read_file(path: &Path, fndefs: &FndefMap, limits: &Limits) -> Result<(ImportInput, PartsRead), Unread> {
    use ew_checks::rules::imp;
    let name = crate::catalog::base_name(path);
    let said = |e: &ImportError| {
        let say = e.say();
        let why = match say.arg("file") {
            Some(ew_interop_api::Arg::Text(file)) if say.kind == "refused-limit-of" && *file == name => {
                let (_, args) = say.stored();
                ew_interop_api::Say::from_stored("refused-limit", &args)
                    .map(|s| imp::import_text(&s))
                    .unwrap_or_else(|| imp::import_text(say))
            }
            _ => imp::import_text(say),
        };
        Unread::Why(why)
    };
    let input = read_input(path, crate::catalog::table_limits()).map_err(|e| match e {
        CatalogError::Import(e) => said(&e),
        _ => Unread::Why(imp::file_unopened_text()),
    })?;
    let sizes = [input.bytes().len() as u64];
    let read = crate::import::front_door(input.name(), &sizes, limits, None, || {
        ew_import_eplan::read_parts(&input, fndefs, limits)
    })
    .map_err(|refusal| match refusal {
        crate::import::Refusal::Import(e) => said(&e),
        // The words of an importer's stop name the file.
        other => Unread::Said(other.text()),
    })?;
    Ok((input, read))
}

/// The lines of `read` counted on from `before`, so that the rows of several files stay apart; its last line.
fn count_on(read: &mut PartsRead, before: u32) -> u32 {
    let mut last = before;
    let drafts = read.drafts.iter_mut().map(|d| &mut d.line);
    let notes = (read.entries.iter_mut()).filter_map(|e| e.location.as_mut()?.line.as_mut());
    for line in drafts.chain(notes) {
        *line = line.saturating_add(before);
        last = last.max(*line);
    }
    last
}

/// Imports an EDZ or a parts XML into the writable library `library` ([`crate::catalog::import_parts_into_library`]):
/// the parts with their new manufacturers, under the library's lock, changed parts as the next patch version with
/// `bump`. `terms` adds the terms notice's entry (EW-IMP-201) to the report: the front end showed it.
///
/// # Errors
///
/// As [`crate::catalog::import_into_library`].
pub fn import_into_library(
    reg: &mut library::Registry,
    library: Uuid,
    input: &ImportInput,
    fndefs: &FndefMap,
    write: (Option<Date>, bool, bool),
    terms: bool,
) -> Result<LibraryImport, CatalogError> {
    let (as_of, bump, take_over) = write;
    let part = crate::catalog::LibraryPart::take(reg, library, Word::File)?;
    let import = parse_for_library(&part, input, fndefs, (as_of, bump), terms)?;
    part.write(reg, import, take_over)
}

/// The parse of [`import_into_library`] against the registry's part `part`, taken first: it needs no registry, so it
/// runs on a job's thread (File ▸ Import…'s Add to my parts library), and
/// [`crate::catalog::LibraryPart::write`] writes its result at the end. `read` is the import date and whether it bumps
/// changed parts.
///
/// # Errors
///
/// As [`import_into_library`], without the write's.
pub fn parse_for_library(
    part: &crate::catalog::LibraryPart,
    input: &ImportInput,
    fndefs: &FndefMap,
    read: (Option<Date>, bool),
    terms: bool,
) -> Result<PartsImport, CatalogError> {
    let mut import = part.parse(
        (input.name(), input.bytes().len() as u64),
        &Limits::default(),
        read,
        &|target, master, lay| parts_import(input, fndefs, master, target, lay),
    )?;
    if terms {
        import.report.entries.insert(0, terms_entry(input.name()));
    }
    Ok(import)
}

// -------------------------------------------------------------------------------------------------------------------
// Report spreadsheets

pub use ew_import_eplan::{ReportMap, ReportTarget, report_presets};

/// The file of the report mapping saved under `key` (doc 14 §5.4): `<config dir>/imports/eplan-report-<key>.toml`.
///
/// # Errors
///
/// [`CatalogError::SourceKey`] for a key that is not a file name.
pub fn report_map_path(config_dir: &Path, key: &str) -> Result<std::path::PathBuf, CatalogError> {
    crate::catalog::check_source_key(key).map_err(CatalogError::SourceKey)?;
    Ok(config_dir
        .join(crate::catalog::MAPS_DIR)
        .join(format!("eplan-report-{key}.toml")))
}

/// Saves `map` under `key` (creating `imports/`), replacing an earlier one.
///
/// # Errors
///
/// [`CatalogError::SourceKey`], or [`CatalogError::Io`] when the file cannot be written.
pub fn save_report_map(config_dir: &Path, key: &str, map: &ReportMap) -> Result<(), CatalogError> {
    let path = report_map_path(config_dir, key)?;
    let io = |e| CatalogError::Io(format!("eplan-report-{key}.toml"), e);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(&path, map.to_toml()).map_err(io)
}

/// The mapping saved under `key`, else `None`.
pub fn load_report_map(config_dir: &Path, key: &str) -> Option<ReportMap> {
    let path = report_map_path(config_dir, key).ok()?;
    if std::fs::metadata(&path).ok()?.len() > MAX_MAP_BYTES {
        return None;
    }
    ReportMap::from_toml(&std::fs::read_to_string(path).ok()?).ok()
}

/// The records of a report spreadsheet as a batch for a new project without drawings: the file (CSV with its delimiter
/// found, or XLSX; `map.sheet` or the first sheet) read as a table, the header row found, the rows mapped by
/// [`ew_import_eplan::read_report`] under the front door. `key` names the lineage (the mapping's key).
///
/// # Errors
///
/// [`crate::import::Refusal`] for a file or a mapping the table does not fit, or an importer that panicked.
pub fn report_batch(
    input: &ImportInput,
    map: &ReportMap,
    key: &str,
) -> Result<crate::import::ImportBatch, crate::import::Refusal> {
    let limits = ew_import_catalog::table_limits();
    let reg = library::Registry::starter_only();
    let fndefs: Vec<LibDocument> = [
        starter::FN_TERMINAL,
        starter::FN_TERMINAL_PE,
        starter::FN_BLACKBOX,
    ]
    .iter()
    .filter_map(|k| starter_fndef(&reg, k))
    .collect();
    let sizes = [input.bytes().len() as u64];
    crate::import::front_door(input.name(), &sizes, &limits, None, || {
        let table = report_table(input, map)?;
        ew_import_eplan::read_report(
            &table,
            map,
            (input.name(), input.sha256(), input.bytes().len() as u64),
            key,
            &fndefs,
        )
    })
}

/// The table of `input` for `map`: the rows of its sheet (the first when the map names none) below the header row, which
/// is the one that holds the map's headers.
fn report_table(input: &ImportInput, map: &ReportMap) -> Result<ew_import_eplan::ReportTable, ImportError> {
    let limits = ew_import_catalog::table_limits();
    let bytes: &[u8] = input.bytes();
    let format = ew_import_catalog::SourceFormat::detect(bytes);
    let names: Vec<&str> = map.columns.values().map(String::as_str).collect();
    let sheet = map.sheet.as_deref();
    let table = ew_import_catalog::sheet::read_sheet(
        bytes,
        format,
        sheet,
        ew_import_catalog::TableKind::Report,
        &names,
        &limits,
    )?;
    Ok(ew_import_eplan::ReportTable {
        header_line: table.header_line,
        above: table.above_said(),
        errors: table.errors_said(),
        rows: table.text_rows(),
        headers: table.headers,
    })
}

/// The names of the `maps` whose every column is a header of `input`, in the order given: the column mapper's offer.
pub fn fitting_maps(input: &ImportInput, maps: &[(String, ReportMap)]) -> Vec<String> {
    maps.iter()
        .filter(|(_, map)| {
            report_table(input, map).is_ok_and(|t| {
                map.columns
                    .values()
                    .all(|h| t.headers.iter().any(|x| x == h.trim()))
            })
        })
        .map(|(n, _)| n.clone())
        .collect()
}

// -------------------------------------------------------------------------------------------------------------------
// A project's part copies

/// The part copies an import updates: what matched, what did not, and the plan (a previewed `library.update`).
#[derive(Debug)]
pub struct PartUpdates {
    /// The plan of the copies the file changes; `None` when no matched copy differs.
    pub plan: Option<UpdatePlan>,
    /// The part numbers of the file the project holds a copy of, each with the copy's ID, in file order.
    pub matched: Vec<(String, Uuid)>,
    /// The part numbers of the file the project holds no copy of.
    pub unmatched: Vec<String>,
    /// The part numbers of the file that two or more of the project's copies carry: left alone.
    pub ambiguous: Vec<String>,
    /// The part numbers of the file whose copies stay as they are where the file says otherwise, each with what stays,
    /// in words; a copy that changes says it in its lines of the plan.
    pub stays: Vec<(String, Vec<crate::Text>)>,
}

impl Session {
    /// Reads `input` (an EDZ, a parts XML or a part XML) for this project's part copies
    /// ([`Session::update_parts_from_import`]): its manufacturers resolve through the installed libraries and the
    /// project's own manufacturer copies, the parts are project-local ones, and nothing is written.
    ///
    /// # Errors
    ///
    /// [`crate::import::Refusal`] for a file refused as a whole or an importer that panicked.
    pub fn eplan_parts(
        &self,
        input: &ImportInput,
        fndefs: &FndefMap,
        as_of: Option<Date>,
    ) -> Result<PartsImport, crate::import::Refusal> {
        self.eplan_parts_read(as_of).run(input, fndefs)
    }

    /// What [`Session::eplan_parts`] takes from the session (the manufacturers and the project), so that its read can
    /// run on another thread ([`EplanPartsRead::run`]).
    pub fn eplan_parts_read(&self, as_of: Option<Date>) -> EplanPartsRead {
        let q = self.query();
        let mut master = crate::catalog::manufacturer_master(self.libraries());
        // A maker the libraries name stands once: the project's copy of it would make the file's name ambiguous.
        for (_, c) in q.manufacturers().iter() {
            if !master.iter().any(|m| m.item.key == c.item.key) {
                master.push((**c).clone());
            }
        }
        EplanPartsRead {
            master,
            library: q.project().id.as_uuid(),
            as_of,
        }
    }
}

/// The read of [`Session::eplan_parts`] without the session: the manufacturers it resolves through and the project the
/// parts are local to ([`Session::eplan_parts_read`]).
#[derive(Clone, Debug)]
pub struct EplanPartsRead {
    master: Vec<LibCopy<Manufacturer>>,
    library: Uuid,
    as_of: Option<Date>,
}

impl EplanPartsRead {
    /// Reads `input` as [`Session::eplan_parts`] does.
    ///
    /// # Errors
    ///
    /// [`crate::import::Refusal`] for a file refused as a whole or an importer that panicked.
    pub fn run(&self, input: &ImportInput, fndefs: &FndefMap) -> Result<PartsImport, crate::import::Refusal> {
        let none = |_: Uuid| None;
        let target = self.target(&none);
        let sizes = [input.bytes().len() as u64];
        crate::import::front_door(input.name(), &sizes, &target.limits, None, || {
            // Laid over the project's copies when they are updated ([`Session::update_parts_from_import`]).
            let lay = crate::part_store::Functions::default();
            parts_import(input, fndefs, &self.master, &target, &lay.lay(Word::File))
        })
        // A project takes no document file, so none is held for it.
        .map(|mut import| {
            import.files.clear();
            import
        })
    }

    /// Reads the files `paths` as [`EplanPartsRead::run`] reads one, their parts together; a file that does not read
    /// is left out. `paths` is taken one file at a time.
    ///
    /// # Errors
    ///
    /// [`crate::import::Refusal`] where placing the parts panicked.
    pub fn run_files<'p>(
        &self,
        paths: impl IntoIterator<Item = &'p PathBuf>,
        fndefs: &FndefMap,
    ) -> Result<PartsImport, crate::import::Refusal> {
        let none = |_: Uuid| None;
        let lay = crate::part_store::Functions::default();
        parts_import_files(
            paths,
            &[],
            fndefs,
            &self.master,
            &self.target(&none),
            &lay.lay(Word::File),
            false,
        )
        .map(|read| read.import)
    }

    /// The target of parts local to the project.
    fn target<'a>(&self, none: &'a dyn Fn(Uuid) -> Option<LibCopy<ew_schema::Part>>) -> CatalogTarget<'a> {
        CatalogTarget {
            library: self.library,
            as_of: self.as_of,
            bump: false,
            limits: Limits::default(),
            existing: none,
            local_manufacturers: false,
            shared: &[],
        }
    }
}

impl Session {
    /// The previewed update of this project's part copies from the parts of `import` (an EDZ or parts XML read by
    /// [`parts_import`]; FR-PRT-014): each part of the import is matched to the project's copy of the same
    /// manufacturer and normalised part number, laid over it ([`Session::put_over`]) as the copy's next patch version, and the plan of the
    /// differing copies is made as [`Session::update_from_documents`] makes it (the card's field diff, the devices and
    /// the BOM rows touched). A part the project holds no copy of is listed, never created; a part number two copies
    /// carry is left alone.
    ///
    /// # Errors
    ///
    /// [`ApiError::Cmd`] when the update is refused (a connected CP left unmapped, see the class of the change).
    pub fn update_parts_from_import(&self, import: &PartsImport) -> Result<PartUpdates, ApiError> {
        let q = self.query();
        let mut matched = Vec::new();
        let mut unmatched = Vec::new();
        let mut ambiguous = Vec::new();
        let mut docs: Vec<LibDocument> = Vec::new();
        let mut laid = std::collections::BTreeMap::new();
        let mut stays = Vec::new();
        // The keys of the manufacturers a part may name (the project's copies, the installed libraries' records and
        // those the import creates), by library and item: one maker has one key whichever record names it.
        let mut maker_keys: std::collections::BTreeMap<(Uuid, Uuid), String> =
            std::collections::BTreeMap::new();
        let known = crate::catalog::manufacturer_master(self.libraries())
            .into_iter()
            .chain(q.manufacturers().iter().map(|(_, c)| (**c).clone()))
            .chain(import.manufacturers.iter().filter_map(|d| match d {
                LibDocument::Manufacturer(m) => Some(m.clone()),
                _ => None,
            }));
        for m in known {
            maker_keys.insert(
                (m.library_id.as_uuid(), m.item_id.as_uuid()),
                m.item.key.to_string(),
            );
        }
        // A reference no record answers stands for itself.
        let maker_of = |r: &LibRef| {
            let at = (r.library.as_uuid(), r.item.as_uuid());
            maker_keys
                .get(&at)
                .cloned()
                .unwrap_or_else(|| format!("{}/{}", at.0, at.1))
        };
        for doc in &import.parts {
            let LibDocument::Part(new) = doc else {
                continue;
            };
            let number = new.item.part_number.as_str().to_owned();
            // The maker and the number it has here, else those the file writes ([`PartsImport::forms`]).
            let own = [(maker_of(&new.item.manufacturer), number.clone())];
            let forms = import.forms.get(&new.item_id.as_uuid());
            let hits: Vec<_> = (own.iter().chain(forms.into_iter().flatten()))
                .map(|(maker, written)| {
                    (q.parts().iter())
                        .filter(|(_, c)| self.same_part([&c.item], written, maker).is_some())
                        .map(|(_, c)| c.clone())
                        .collect::<Vec<_>>()
                })
                .find(|hits| !hits.is_empty())
                .unwrap_or_default();
            let [held] = hits.as_slice() else {
                if hits.is_empty() {
                    unmatched.push(number);
                } else {
                    ambiguous.push(number);
                }
                continue;
            };
            matched.push((number.clone(), held.id.as_uuid()));
            let mut new = import
                .read
                .get(&new.item_id.as_uuid())
                .unwrap_or(&new.item)
                .clone();
            // A project takes no document file from an import (doc 07 §3.6): the library's part brings them.
            let mut not_brought = 0usize;
            let memory = held.item.as_read.as_ref().map_or(&[][..], |r| &r.documents);
            let read_docs = new.as_read.as_ref().map_or(&[][..], |r| &r.documents);
            new.documents.retain(|d| {
                let Some(file) = d.file else {
                    return true;
                };
                let held_has =
                    (held.item.documents.iter()).any(|h| h.file.is_some_and(|f| f.sha256 == file.sha256));
                let name = (read_docs.iter().find(|r| r.sha256 == file.sha256))
                    .map_or(d.title.as_str(), |r| r.name.as_str());
                let removed = memory.iter().any(|r| r.sha256 == file.sha256)
                    || memory.iter().any(|r| {
                        r.name == name
                            && !(held.item.documents.iter())
                                .any(|h| h.file.is_some_and(|f| f.sha256 == r.sha256))
                    });
                not_brought += usize::from(!held_has && !removed);
                false
            });
            let (item, mut said) = self.put_over(&q, held, &new, (Word::File, &[]));
            if not_brought > 0 {
                let say = ew_interop_api::EplanSay::DocumentsNotInProject {
                    count: not_brought.into(),
                };
                said.stays.push(ew_checks::rules::imp::import_text(&say.into()));
            }
            if item == held.item {
                stays.extend((!said.stays.is_empty()).then_some((number, said.stays)));
                continue;
            }
            laid.insert(held.id.as_uuid(), said);
            let Some(version) = ew_schema::next_patch(&held.version) else {
                continue;
            };
            let mut copy = LibCopy {
                id: held.id,
                v: held.v,
                library_id: held.library_id,
                item_id: held.item_id,
                version,
                sha256: Sha256([0; 32]),
                item,
            };
            let hash = library_copy_hash(&LibDocument::Part(copy.clone())).unwrap_or([0; 32]);
            copy.sha256 = Sha256(hash);
            docs.push(LibDocument::Part(copy));
        }
        // The starter function definitions the new templates name, which the project does not hold yet, travel with
        // the update (`update_from_documents` embeds what an updated copy names).
        let mut named: Vec<LibRef> = Vec::new();
        for d in &docs {
            if let LibDocument::Part(c) = d {
                named.extend(c.item.function_template.iter().map(|t| t.fndef.clone()));
            }
        }
        named.sort_by_key(|r| (r.library.as_uuid(), r.item.as_uuid()));
        named.dedup_by_key(|r| (r.library.as_uuid(), r.item.as_uuid()));
        for r in named {
            let held: Id<ew_schema::FnDef> =
                Id::from_uuid(ew_ids::v5::lib_copy_id::<()>(r.library.as_uuid(), r.item.as_uuid()).as_uuid());
            if q.fndefs().get(held).is_none()
                && let Ok(doc) = self.libraries().resolve(&r)
            {
                docs.push(doc);
            }
        }
        let plan = match self.update_keeping((&docs, &laid), &[], &[], &[]) {
            Ok(plan) => Some(plan.accepted()?),
            Err(ApiError::NothingToDo) => None,
            Err(e) => return Err(e),
        };
        Ok(PartUpdates {
            plan,
            matched,
            unmatched,
            ambiguous,
            stays,
        })
    }
}
