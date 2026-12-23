// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN part data as the front ends reach it (doc 14 §5.2, §5.3; FR-IMP-025 to FR-IMP-028):
//!
//! - **the reader** ([`parts_import`]): an EDZ or a parts XML through the front door into the parts of a target, by
//!   `ew-import-eplan`'s drafts and `ew-import-catalog`'s placer, the function-definition table the user may extend
//!   ([`fndef_map`]);
//! - **a library** ([`import_into_library`]): the write of [`crate::catalog::import_parts_into_library`], the terms
//!   notice's entry in its report ([`terms_entry`]);
//! - **a project** ([`Session::update_parts_from_import`]): the previewed update of the project's part copies from
//!   the parts a file holds (FR-PRT-014). An import never creates a part in a project; the copies the file
//!   names (by manufacturer and normalised part number) are updated, field by field, through `library.update`.

use std::path::Path;

use ew_format::library_copy_hash;
use ew_ids::{Id, Uuid};
use ew_import_eplan::{IMPORTER_ID, IMPORTER_VERSION};
use ew_interop_api::pn_norm;
use ew_schema::{
    FreeProp, LibCopy, LibDocument, LibRef, Manufacturer, MechData, Part, PartKind, Sha256, starter,
};

pub use ew_import_eplan::{FndefMap, PartsRead, is_edz};

use crate::catalog::{
    CatalogError, CatalogTarget, Date, ImportError, ImportInput, ImportReport, LibraryImport, Limits,
    PartsImport, ReportEntry, Severity,
};
use crate::import::MapFileError;
use crate::library_ops::{ApiError, UpdatePlan};
use crate::{Session, library};

/// The file of the user's own function-definition rows below the configuration directory's `imports` folder.
pub const FNDEF_MAP_FILE: &str = "fndef-map.toml";

/// The largest `fndef-map.toml` read (a table of a few hundred rows).
const MAX_MAP_BYTES: u64 = 1024 * 1024;

/// What starter function definition `key` is to the import's fluid rules (doc 14 §5.2.1): a mark's, which has no
/// point; else a valve's, a cylinder's or another fluid piece's, by the card of What is it? its category is for
/// ([`ew_derive::part_fields::PneuKind::of_function`]); a valve's with the solenoids and the pilot ports it names, and
/// its variants: the other valve functions of its way and positions.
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
    if d.item.cps.is_empty() {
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

/// The designations of starter function definition `key`'s points, in its order (doc 14 §5.2.1 rule 9).
fn points_of(key: &str) -> Vec<String> {
    crate::output::starter_fndef_by_key(key).map_or_else(Vec::new, |d| {
        (d.item.cps.iter())
            .map(|c| c.designation.as_str().to_owned())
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
/// `master`. The file's findings and the placer's make one report, whose source is the file as `ew-import-eplan`
/// detected it.
///
/// # Errors
///
/// [`ImportError`] when the file as a whole cannot be read ([`ew_import_eplan::read_parts`]).
pub fn parts_import(
    input: &ImportInput,
    fndefs: &FndefMap,
    master: &[LibCopy<Manufacturer>],
    target: &CatalogTarget<'_>,
) -> Result<PartsImport, ImportError> {
    let read = ew_import_eplan::read_parts(input, fndefs, &target.limits)?;
    let mut report = ImportReport::new(
        IMPORTER_ID,
        IMPORTER_VERSION,
        ew_interop_api::SourceInfo {
            name: input.name().to_owned(),
            sha256: input.sha256(),
            size: input.bytes().len() as u64,
            format: read.format.to_owned(),
            format_version: None,
            detail: None,
        },
    );
    report.entries = read.entries;
    report.stats.suppressed = read.suppressed;
    let mut placer = ew_import_catalog::Placer::new(report, input.name(), master, target).merging(merged);
    for draft in &read.drafts {
        placer.place(draft);
    }
    Ok(placer.finish())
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
    let part = crate::catalog::LibraryPart::take(reg, library)?;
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
        &|target, master| parts_import(input, fndefs, master, target),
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

/// Every record with text of the sheet `sheet` of `input` (the first when `None`; a CSV has one table).
fn records_of(input: &ImportInput, sheet: Option<&str>) -> Result<Vec<Vec<String>>, ImportError> {
    use ew_import_catalog::sheet as reader;
    let limits = ew_import_catalog::table_limits();
    let bytes: &[u8] = input.bytes();
    let format = ew_import_catalog::SourceFormat::detect(bytes);
    let name = match (sheet, format) {
        (Some(s), _) => s.to_owned(),
        (None, ew_import_catalog::SourceFormat::Xlsx) => reader::sheet_names(bytes, &limits)?
            .into_iter()
            .next()
            .ok_or_else(|| ImportError::malformed(ew_interop_api::RefuseSay::WorkbookNoSheet, None))?,
        (None, _) => String::new(),
    };
    reader::read_rows(bytes, format, &name, &limits)
}

/// The table of `input` for `map`: the records of its sheet (the first when the map names none) and the header row.
fn report_table(input: &ImportInput, map: &ReportMap) -> Result<ew_import_eplan::ReportTable, ImportError> {
    let records = records_of(input, map.sheet.as_deref())?;
    let wanted: Vec<&str> = map.columns.values().map(String::as_str).collect();
    ew_import_eplan::ReportTable::from_records(&records, map.header_row, &wanted)
        .ok_or_else(|| ImportError::malformed(ew_interop_api::RefuseSay::NoHeaderRow, None))
}

/// The columns of a report spreadsheet as the column mapper shows them, and the 1-based row of the header among the
/// rows with text: the row of the first 20 that has most cells filled (the earliest on a tie), since an export often
/// starts with a title; each column with its first value below the header.
///
/// # Errors
///
/// [`ImportError`] for a table that cannot be read or has no header.
pub fn report_columns(input: &ImportInput) -> Result<(Vec<crate::catalog::TableColumn>, u32), ImportError> {
    let records = records_of(input, None)?;
    let filled = |r: &Vec<String>| r.iter().filter(|c| !c.trim().is_empty()).count();
    let best = records.iter().take(20).map(filled).max().unwrap_or(0);
    let at = records
        .iter()
        .take(20)
        .position(|r| filled(r) == best && best > 0)
        .ok_or_else(|| ImportError::malformed(ew_interop_api::RefuseSay::NoHeaderRow, None))?;
    let columns = records[at]
        .iter()
        .enumerate()
        .map(|(i, h)| crate::catalog::TableColumn {
            header: h.trim().to_owned(),
            sample: records[at + 1..]
                .iter()
                .filter_map(|r| r.get(i))
                .map(|c| c.trim())
                .find(|c| !c.is_empty())
                .unwrap_or_default()
                .to_owned(),
        })
        .collect();
    Ok((columns, u32::try_from(at + 1).unwrap_or(1)))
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
}

/// The held copy `held` with what the imported part `new` knows laid over it: the description, the numbers, the
/// pins, the function template with the solenoids it names (a held piece on pins the file gives no piece staying on
/// them), the free properties, the size, the importer's own members and its provenance; of its pneumatic section (doc
/// 14 §5.2.1 rule 12) a cylinder's piston and stroke, a port's thread and a tube's colour where the held part has none,
/// so what a person typed stays. What the file does not carry (technical data, category, contacts, the other sections,
/// the potential roles of unchanged pins) stays, and so do the held pieces whose ports are the file's
/// ([`pieces_stay`]). A held black box is the import's own fallback, never kept over what
/// the file's reading now gives its pins (a piece, waiting wires, no piece for a tube or a fitting); a pin a person typed
/// clamp data on that goes is named in a note (rule 12, EW-IMP-211).
fn merged(held: &Part, new: &Part) -> (Part, Vec<ReportEntry>) {
    let out = merged_part(held, new);
    let gone: Vec<&str> = (held.cp_pattern.iter())
        .filter(|c| typed(c) && !out.cp_pattern.iter().any(|o| o.designation == c.designation))
        .map(|c| c.designation.as_str())
        .collect();
    let mut notes = Vec::new();
    if !gone.is_empty() {
        notes.push(ReportEntry::new(
            crate::import::Code::imp(211),
            Severity::Warning,
            ew_interop_api::EplanSay::TypedPinsDropped {
                part: ew_interop_api::Datum::from_file(new.part_number.as_str()),
                pins: ew_interop_api::Datum::from_file(gone.join(", ")),
            },
        ));
    }
    (out, notes)
}

/// Whether a person typed clamp data on pin `c`: what the import never writes on a pin.
fn typed(c: &ew_schema::CpData) -> bool {
    c.potential_role.is_some()
        || c.output.is_some()
        || c.level.is_some()
        || c.side.is_some()
        || c.clamp.is_some()
        || c.clamp_type.is_some()
        || c.csa_min.is_some()
        || c.csa_max.is_some()
        || c.max_conductors.is_some()
        || c.twin_ferrule
        || c.face.is_some()
}

/// Whether template entry `t` is the generic black box, the import's fallback for a function it does not know.
fn black_box(t: &ew_schema::TemplateFn) -> bool {
    crate::output::starter_fndef_key(t.fndef.item.as_uuid()) == Some(ew_schema::starter::FN_BLACKBOX)
}

/// The pins of `held` its pieces stay on when the file's part `new` is laid over it, each with the file's pin that is it
/// (doc 14 §5.2.1 rule 12): what a person chose a part to be is not undone by a file, which cannot know it (a cushion, a
/// magnetic piston, a coil the terminal drives). They stay where the ports they draw are as many as the file's pieces
/// draw, each the port of its name where both name the same, else in order; and where the file has no piece but a
/// black box. `None`: the file's pieces take their place.
fn pieces_stay(held: &Part, new: &Part) -> Option<Vec<(String, String)>> {
    let pieces = |p: &Part| crate::part_pieces::pieces_of(p);
    let (ours, theirs) = (pieces(held), pieces(new));
    if ours.is_empty() || new.function_template.is_empty() {
        return None;
    }
    let ports = |rows: &[crate::part_pieces::PieceRow]| -> Vec<String> {
        (rows.iter())
            .flat_map(crate::part_pneumatic::fluid_ports)
            .map(|(name, _)| name)
            .collect()
    };
    let (h, n) = (ports(&ours), ports(&theirs));
    if !theirs.is_empty() && (h.is_empty() || h.len() != n.len()) {
        return None;
    }
    let mut pairs: Vec<(String, String)> = if n.iter().all(|p| h.contains(p)) {
        n.iter().map(|p| (p.clone(), p.clone())).collect()
    } else {
        h.into_iter().zip(n).collect()
    };
    // The other pins are the file's of their name (a coil's).
    for c in &held.cp_pattern {
        let name = c.designation.as_str();
        if !pairs.iter().any(|(h, n)| h == name || n == name) {
            pairs.push((name.to_owned(), name.to_owned()));
        }
    }
    Some(pairs)
}

/// The pins and the template of `held` with its own pieces staying on the pins `pairs` names ([`pieces_stay`]): the
/// file's facts of each pin on it, and in the place of a held black box what the file gives its pins.
fn with_own_pieces(held: &Part, new: &Part, pairs: &[(String, String)], out: &mut Part) {
    let pins_of = |p: &Part, t: &ew_schema::TemplateFn| -> Vec<String> {
        (t.cps.iter())
            .filter_map(|i| p.cp_pattern.iter().find(|c| c.idx == *i))
            .map(|c| c.designation.as_str().to_owned())
            .collect()
    };
    // A black box the file still gives stays as it is; another goes, with the pins it alone took.
    let still = |t: &ew_schema::TemplateFn| {
        (new.function_template.iter()).any(|n| black_box(n) && pins_of(new, n) == pins_of(held, t))
    };
    let (kept, gone): (Vec<_>, Vec<_>) =
        (held.function_template.iter().cloned()).partition(|t| !black_box(t) || still(t));
    let taken: Vec<u16> = kept.iter().flat_map(|t| t.cps.clone()).collect();
    let boxed: Vec<u16> = (gone.iter().flat_map(|t| t.cps.clone()))
        .filter(|i| !taken.contains(i))
        .collect();
    let freed: Vec<String> = gone.iter().flat_map(|t| pins_of(held, t)).collect();
    let mut template = kept;
    let mut cps: Vec<ew_schema::CpData> = (held.cp_pattern.iter())
        .filter(|c| !boxed.contains(&c.idx))
        .cloned()
        .collect();
    for t in &new.function_template {
        let names = pins_of(new, t);
        if !names.iter().any(|n| freed.contains(n)) {
            continue;
        }
        let mut on = Vec::new();
        for c in t
            .cps
            .iter()
            .filter_map(|i| new.cp_pattern.iter().find(|c| c.idx == *i))
        {
            let at = cps.iter().find(|h| h.designation == c.designation).map(|h| h.idx);
            on.push(at.unwrap_or_else(|| {
                let before = (held.cp_pattern.iter()).find(|h| h.designation == c.designation);
                let mut pin = before.unwrap_or(c).clone();
                pin.idx = (cps.iter().map(|h| h.idx).max()).map_or(0, |i| i.saturating_add(1));
                let idx = pin.idx;
                cps.push(pin);
                idx
            }));
        }
        template.push(ew_schema::TemplateFn {
            cps: on,
            main: false,
            ..t.clone()
        });
    }
    let mut pattern = ew_schema::KeyedList::new();
    for mut c in cps {
        let file = (pairs.iter().find(|(h, _)| *h == c.designation.as_str()))
            .map_or(c.designation.as_str(), |(_, n)| n.as_str());
        if let Some(n) = new.cp_pattern.iter().find(|n| n.designation.as_str() == file) {
            c.extra.extend(n.extra.clone());
        }
        pattern.insert(c);
    }
    out.cp_pattern = pattern;
    out.function_template = template;
}

/// [`merged`]'s part.
pub(crate) fn merged_part(held: &Part, new: &Part) -> Part {
    let mut out = held.clone();
    if !new.description.is_empty() {
        out.description = new.description.clone();
    }
    if new.type_designation.is_some() {
        out.type_designation = new.type_designation.clone();
    }
    if new.order_number.is_some() {
        out.order_number = new.order_number.clone();
    }
    if new.kind != PartKind::Device {
        out.kind = new.kind.clone();
    }
    let own = pieces_stay(held, new);
    if let Some(pairs) = &own {
        with_own_pieces(held, new, pairs, &mut out);
    } else if !new.cp_pattern.is_empty() {
        let mut cps = ew_schema::KeyedList::new();
        for cp in &new.cp_pattern {
            // What a person typed on a pin goes over to the file's pin of the same name, wherever it now stands.
            let same = (held.cp_pattern.iter())
                .find(|h| h.idx == cp.idx && h.designation == cp.designation)
                .or_else(|| held.cp_pattern.iter().find(|h| h.designation == cp.designation));
            cps.insert(match same {
                Some(h) => {
                    let mut kept = h.clone();
                    kept.idx = cp.idx;
                    kept.extra.extend(cp.extra.clone());
                    kept
                }
                None => cp.clone(),
            });
        }
        out.cp_pattern = cps;
    }
    let fluid = new.sections.fluid.clone().unwrap_or_default();
    if own.is_some() {
        // Its solenoids are its own coils': they stay with the pieces.
    } else if !new.function_template.is_empty() {
        // A held piece on pins the file gives no piece stays, on those pins by their names (doc 14 §5.2.1 rule 12):
        // the electrical piece a person chose for an imported sensor's wires.
        let taken: Vec<u16> = new.function_template.iter().flat_map(|t| t.cps.clone()).collect();
        let loose = |name: &str| {
            (out.cp_pattern.iter())
                .find(|c| c.designation.as_str() == name && !taken.contains(&c.idx))
                .map(|c| c.idx)
        };
        let mut template = new.function_template.clone();
        for t in held.function_template.iter().filter(|t| !black_box(t)) {
            let names: Vec<&str> = (t.cps.iter())
                .filter_map(|i| held.cp_pattern.iter().find(|c| c.idx == *i))
                .map(|c| c.designation.as_str())
                .collect();
            let cps: Option<Vec<u16>> = names.iter().map(|n| loose(n)).collect();
            if let Some(cps) = cps.filter(|c| !c.is_empty()) {
                template.push(ew_schema::TemplateFn {
                    cps,
                    main: false,
                    ..t.clone()
                });
            }
        }
        out.function_template = template;
        // A valve's solenoids are its template's coils (doc 07 §5.14 rule 4): they come with the template.
        if !fluid.solenoids.is_empty()
            || out
                .sections
                .fluid
                .as_ref()
                .is_some_and(|f| !f.solenoids.is_empty())
        {
            out.sections.fluid.get_or_insert_with(Default::default).solenoids = fluid.solenoids.clone();
        }
    } else if new.kind == PartKind::Tube || fluid.fitting.is_some() {
        // A tube or a fitting has no piece: the held black box goes, with the pins it alone took.
        let boxed: Vec<u16> = (held.function_template.iter().filter(|t| black_box(t)))
            .flat_map(|t| t.cps.clone())
            .collect();
        out.function_template.retain(|t| !black_box(t));
        let kept: Vec<u16> = out.function_template.iter().flat_map(|t| t.cps.clone()).collect();
        let gone: Vec<u16> = boxed.into_iter().filter(|i| !kept.contains(i)).collect();
        let mut cps = ew_schema::KeyedList::new();
        for c in out.cp_pattern.iter().filter(|c| !gone.contains(&c.idx)) {
            cps.insert(c.clone());
        }
        out.cp_pattern = cps;
    }
    if let Some(sizes) = fluid.cylinder {
        let kept = (out.sections.fluid.get_or_insert_with(Default::default).cylinder)
            .get_or_insert_with(Default::default);
        kept.piston = kept.piston.or(sizes.piston);
        kept.stroke = kept.stroke.or(sizes.stroke);
    }
    // A port's thread and a tube's colour where the held part has none: what a person typed stays (rule 12).
    for port in &fluid.ports {
        let mut port = port.clone();
        // On the port of the held piece the file's is.
        if let Some(pairs) = &own {
            let ours = pairs.iter().find(|(_, n)| *n == port.designation.as_str());
            let Some(name) = ours.and_then(|(h, _)| h.parse().ok()) else {
                continue;
            };
            port.designation = name;
        }
        let ports = &mut out.sections.fluid.get_or_insert_with(Default::default).ports;
        match ports
            .iter_mut()
            .find(|p| p.designation == port.designation && p.position.is_none())
        {
            Some(p) => p.thread = p.thread.take().or(port.thread),
            None => ports.push(port),
        }
    }
    if let Some(colour) = fluid.tube.and_then(|t| t.colour) {
        let tube = (out.sections.fluid.get_or_insert_with(Default::default).tube)
            .get_or_insert_with(Default::default);
        tube.colour = tube.colour.take().or(Some(colour));
    }
    if fluid.fitting.is_some() {
        (out.sections.fluid.get_or_insert_with(Default::default).fitting)
            .get_or_insert_with(Default::default);
    }
    for f in &new.free_props {
        let f: FreeProp = f.clone();
        out.free_props.insert(f);
    }
    if let Some(n) = &new.mech {
        let mut m: MechData = out.mech.clone().unwrap_or_default();
        m.width = n.width.or(m.width);
        m.height = n.height.or(m.height);
        m.depth = n.depth.or(m.depth);
        out.mech = Some(m);
    }
    out.extra.extend(new.extra.clone());
    for s in &new.meta.sources {
        if !out.meta.sources.contains(s) {
            out.meta.sources.push(s.clone());
        }
    }
    out.meta.as_of = new.meta.as_of.or(held.meta.as_of);
    if new.meta.licence.is_some() {
        out.meta.licence = new.meta.licence.clone();
    }
    out.meta.foreign_terms |= new.meta.foreign_terms;
    out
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
        let target = CatalogTarget {
            library: self.library,
            as_of: self.as_of,
            bump: false,
            limits: Limits::default(),
            existing: &none,
            local_manufacturers: false,
            shared: &[],
        };
        let sizes = [input.bytes().len() as u64];
        crate::import::front_door(input.name(), &sizes, &target.limits, None, || {
            parts_import(input, fndefs, &self.master, &target)
        })
    }
}

impl Session {
    /// The previewed update of this project's part copies from the parts of `import` (an EDZ or parts XML read by
    /// [`parts_import`]; FR-PRT-014): each part of the import is matched to the project's copy of the same
    /// manufacturer and normalised part number, laid over it ([`merged`]) as the copy's next patch version, and the plan of the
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
            let own = [(maker_of(&new.item.manufacturer), pn_norm(&number))];
            let forms = import.forms.get(&new.item_id.as_uuid());
            let hits: Vec<_> = (own.iter().chain(forms.into_iter().flatten()))
                .map(|(maker, norm)| {
                    (q.parts().iter())
                        .filter(|(_, c)| {
                            pn_norm(c.item.part_number.as_str()) == *norm
                                && maker_of(&c.item.manufacturer) == *maker
                        })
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
            matched.push((number, held.id.as_uuid()));
            let item = merged_part(&held.item, &new.item);
            if item == held.item {
                continue;
            }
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
        for r in named {
            let held: Id<ew_schema::FnDef> =
                Id::from_uuid(ew_ids::v5::lib_copy_id::<()>(r.library.as_uuid(), r.item.as_uuid()).as_uuid());
            if q.fndefs().get(held).is_none()
                && let Ok(doc) = self.libraries().resolve(&r)
            {
                docs.push(doc);
            }
        }
        let plan = match self.update_from_documents(&docs, &[]) {
            Ok(plan) => Some(plan),
            Err(ApiError::NothingToDo) => None,
            Err(e) => return Err(e),
        };
        Ok(PartUpdates {
            plan,
            matched,
            unmatched,
            ambiguous,
        })
    }
}
