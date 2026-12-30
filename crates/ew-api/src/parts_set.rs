// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The set an import brings into Parts (doc 07 §3.6, §5.9): a table mapped to the part's declared fields, or one or
//! several EPLAN parts files, read against My parts. Each row is what it is to what he has: new, changed, the same, or refused with its
//! reason, and a row with a part says what it lacks. Nothing is written until [`Session::save_set`] writes the new and
//! the changed parts into My parts, reading the file again against My parts as it is then.
//!
//! A row of a table is laid over the part My parts holds of its maker and number, else over the part its Like column
//! names, else over a new part of its kind, and its texts are typed into that part's sheet as a person types them
//! ([`Session::set_draft_field`]): the sheet reads and checks them, and the sheet's words say why a text does not read.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use ew_ids::Uuid;
use ew_import_catalog::{Build, Built, MapError, Member, RowRefusal, RowStatus};
use ew_interop_api::{CatalogSay, Datum, PartMember, Say};
use ew_mltext::LangTag;
use ew_schema::{DocumentKind, Kind, LibCopy, LibDocument, Manufacturer, Part, PartDocument};
use serde_json::{Map, Value};

use crate::catalog::{
    CatalogError, CatalogTarget, ColumnMap, ImportInput, Limits, PartsImport, manufacturer_master,
    table_limits,
};
use crate::eplan::{FileGave, FilesRead, FndefMap};
use crate::output::asked_of_a_file;
use crate::part_cable::{PRE_ASSEMBLED, TickAndUnit};
use crate::part_editor::{DraftMessage, PartDraftError, PartSheet};
use crate::part_store::{Functions, Word, put};
use crate::{Session, library};

/// The words a column names a size by that several kinds share: each goes to the field of that name the row's kind has
/// (a cabinet's outer size, a plate's size, a device's size in the cabinet).
pub const SHARED_SIZES: [&str; 3] = ["width", "height", "depth"];

/// The columns of a cable's cores (Cable ▸ Cores and the cores' cross-section): the sheet's Cores form as "Cores: n,
/// Named: Numbers", without a protective conductor or a shield ([`crate::part_cable`]); a column of each.
pub const CABLE_CORES: [&str; 2] = ["cable.cores", "cable.csa"];

/// The cable's outer diameter, whose one home on the sheet is its Cores form.
pub(crate) const OUTER_DIAMETER: &str = "sections.cable.outer_diameter";

/// The column of the web address of a part's datasheet (doc 07 §3.6), which is no field of the sheet. A path to a
/// file is no address, and is not followed: a table from outside would choose what is read from the person's disk.
pub const DATASHEET: &str = "datasheet";

/// The web address of the datasheet of `documents`, which the column [`DATASHEET`] reads and writes.
pub(crate) fn datasheet_address(documents: &[PartDocument]) -> Option<&str> {
    (documents.iter())
        .filter(|d| d.kind == DocumentKind::Datasheet)
        .find_map(|d| d.url.as_deref())
}

/// The fields a column of a table goes to (doc 07 §3.6), in the declaration's order: every field of a part that is one
/// value typed or chosen (the maker included), the sizes several kinds share once as [`SHARED_SIZES`], and the named
/// technical values as `tech_data.<key>`. A reference to another part (a cabinet's plate) is chosen in the place, not
/// typed in a table.
pub fn field_columns() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for f in ew_derive::part_fields::PART_FIELDS {
        if !a_column_fills(f) {
            continue;
        }
        let last = f.path.rsplit('.').next().unwrap_or(f.path);
        let path = match SHARED_SIZES.iter().find(|s| **s == last) {
            Some(shared) if f.path.contains('.') => *shared,
            _ => f.path,
        };
        if !out.contains(&path) {
            out.push(path);
        }
        // A cable's cores beside its outer diameter.
        if f.path == OUTER_DIAMETER {
            out.extend(CABLE_CORES);
        }
    }
    out.push(DATASHEET);
    out
}

/// Whether a column of a table fills field `f`: one value typed or chosen, the maker by name; never another part, which
/// is chosen in the place, nor a list's member.
fn a_column_fills(f: &ew_derive::part_fields::PartField) -> bool {
    use ew_derive::part_fields::{Entry, Form};
    !f.path.contains('[')
        && match f.entry {
            Entry::Form(Form::Maker) => true,
            Entry::Field => !crate::part_rows::names_a_part(f.path),
            _ => false,
        }
}

/// The column map `member ← header` of `pairs` as the program takes it (FT-2546): [`ColumnMap::new`], and every field it
/// names that the reader does not read itself is one a column goes to ([`field_columns`], or a field such a word stands
/// for, as `mech.width`). A field no part has
/// (`sections.nothing.here`) is refused as no part member, one a part has that is not typed as one value
/// (`mech.rail_offset`) as such, when the map is made, so no row of the table is refused for it later.
///
/// # Errors
///
/// As [`ColumnMap::new`]; [`MapError::UnknownMember`] and [`MapError::ReadOnlyMember`] for such a field.
pub fn column_map<'a>(
    sheet: Option<&str>,
    pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<ColumnMap, MapError> {
    let map = ColumnMap::new(sheet, pairs)?;
    checked_map(map)
}

/// `map` when every field it names is one a column goes to ([`column_map`]).
fn checked_map(map: ColumnMap) -> Result<ColumnMap, MapError> {
    let unfit = map.columns().find_map(|(m, _)| unfit(m));
    unfit.map_or(Ok(map), Err)
}

/// `map` without the fields no column goes to ([`column_map`]), and why each is left out: a map saved before such a
/// field was refused is read, never refused for it.
pub(crate) fn fitted_map(map: ColumnMap) -> (ColumnMap, Vec<MapError>) {
    let left: Vec<MapError> = map.columns().filter_map(|(m, _)| unfit(m)).collect();
    if left.is_empty() {
        return (map, left);
    }
    let kept: Vec<(String, String)> = map
        .columns()
        .filter(|(m, _)| unfit(m).is_none())
        .map(|(m, h)| (m.name(), h.to_owned()))
        .collect();
    let pairs = kept.iter().map(|(m, h)| (m.as_str(), h.as_str()));
    // What is left out is never the maker or the part number, which the reader reads itself, so the rest is a map.
    let fitted = ColumnMap::new(map.sheet.as_deref(), pairs).unwrap_or(map);
    (fitted, left)
}

/// Why no column goes to the member `m` of a map: a field no part has, or one not typed as one value.
fn unfit(m: &Member) -> Option<MapError> {
    let Member::Field(f) = m else { return None };
    let declared = ew_derive::part_fields::field(f);
    if m.plain() || field_columns().contains(&f.as_str()) || declared.is_some_and(a_column_fills) {
        return None;
    }
    Some(match declared {
        Some(_) => MapError::ReadOnlyMember(f.clone()),
        None => MapError::UnknownMember(f.clone()),
    })
}

/// The field of a shared size `word` ([`SHARED_SIZES`]) part `part` with pieces `pieces` has
/// (`sections.enclosure.width` of a cabinet, `mech.width` of a device); `None` where its kind has none (a plate's
/// depth, a wire's width).
fn shared_size(word: &str, part: &Part, pieces: &ew_derive::part_fields::Pieces) -> Option<String> {
    use ew_derive::part_fields::{Entry, PART_FIELDS};
    PART_FIELDS
        .iter()
        .filter(|f| f.entry == Entry::Field && f.path.contains('.') && !f.path.contains('['))
        .filter(|f| f.path.rsplit('.').next() == Some(word))
        .find(|f| f.has.holds(part, pieces))
        .map(|f| f.path.to_owned())
}

/// What a row of a set is to what he has.
#[derive(Clone, PartialEq, Debug)]
pub enum SetStatus {
    /// A part My parts does not hold.
    New,
    /// A part of My parts the row changes.
    Changed,
    /// A part of My parts the row leaves as it is.
    Same,
    /// The row repeats an earlier row of the same maker and number, line `0`.
    Repeats(u32),
    /// The row makes no part, with why.
    Refused(SetRefusal),
}

/// Why a row of a set makes no part.
#[derive(Clone, PartialEq, Debug)]
pub enum SetRefusal {
    /// The reader's reason ([`RowRefusal`]).
    Read(RowRefusal),
    /// A text of the row does not read as its field: the column's header and the sheet's refusal, which says why
    /// without naming the column.
    Field {
        /// The column's header; `None` where the file has no column for the field.
        column: Option<String>,
        /// The sheet's refusal (boxed: a command's error is large).
        why: Box<PartDraftError>,
    },
    /// The row's Like column names no part.
    Like(String),
    /// The row's Like column names, by its number alone, parts of several makers.
    LikeSeveral {
        /// The number, as the cell has it.
        number: String,
        /// The makers that have it, by name.
        makers: Vec<String>,
    },
    /// The row names a part he can read that is not his to change (a starter part, a part of another library, a part
    /// only in this project), and differs from it: the part's number and where it lives (the way in: Make my own from
    /// it, or Keep in my parts first).
    NotHis {
        /// The part's number.
        number: String,
        /// Where it lives.
        lives: crate::parts::Lives,
    },
}

/// What the sheet made of a row the importer had no part of My parts for: a refusal, or the part he can read elsewhere
/// that the row is the same as.
#[derive(Clone, Debug)]
enum HostRow {
    Refused(SetRefusal),
    Same(Box<Part>),
}

/// Why a set's Save wrote nothing.
#[derive(Debug)]
pub enum SetSaveError {
    /// My parts changed since the set was read: the set as it reads now, to show and judge again.
    Changed(Box<PartsSet>),
    /// The file no longer reads, or My parts cannot be made or written.
    Catalog(CatalogError),
}

impl From<CatalogError> for SetSaveError {
    fn from(e: CatalogError) -> SetSaveError {
        SetSaveError::Catalog(e)
    }
}

/// One row of a set, in the file's order.
#[derive(Clone, PartialEq, Debug)]
pub struct SetRow {
    /// The row's line in the file.
    pub line: u32,
    /// Its part number (empty where it has none).
    pub number: String,
    /// The part's maker by name; empty for a refused row.
    pub maker: String,
    /// The description.
    pub description: String,
    /// The part's kind as the file spells it (`terminal`); empty for a refused row.
    pub kind: String,
    /// What it is to what he has.
    pub status: SetStatus,
    /// The part as it will be saved; `None` for a refused row.
    pub part: Option<Part>,
    /// The function definitions of the part's pieces ([`Session::part_fndefs`]): what its pneumatic kind, and so the
    /// fields it has and lacks, is read by where it lists no category of its own (doc 07 §5.14 rule 3).
    pub pieces: ew_derive::part_fields::Pieces,
    /// A changed row's members that change, each with what it holds now and what it will hold.
    pub changes: Vec<crate::FieldChange>,
    /// Whether the row names a Like part the row does not use: the part exists already.
    pub like_unused: bool,
    /// The filled cells of the row that its part does not hold (a field its kind has not, a cell another column
    /// wins over), each as the finding the import's report holds of the row ([`SetRow::left_out_said`] words them).
    pub left_out: Vec<Say>,
    /// An EPLAN file's notes on the row's part (doc 14 §5.2.1: where its pieces came from, what it comes in without),
    /// each with its severity, those of what its design leaves out left out; empty for a table's row and a refused one,
    /// and none on documents where nothing of the row is saved ([`SetRow::notes_said`] words them).
    pub notes: Vec<(crate::import::Severity, Say)>,
    /// What became of the pieces and the pins of the part it was laid over, and what stays as it was made (doc 14 §5.2.3
    /// *Words*): lines of What changes ([`SetRow::laid_said`] words them).
    pub laid: Vec<Say>,
}

impl PartsSet {
    /// Whether the set's rows are judged as `other`'s are: each row's line, number, status and changes the same (the
    /// parts a read makes are made anew each time).
    pub fn judged_as(&self, other: &PartsSet) -> bool {
        let judged = |r: &SetRow| (r.line, r.number.clone(), r.status.clone(), r.changes.clone());
        self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| judged(a) == judged(b))
    }
}

impl SetRow {
    /// Whether the part lacks a datum a feature cannot do without (a warning, not a default's note).
    pub fn lacks(&self) -> bool {
        self.part.as_ref().is_some_and(|p| {
            ew_derive::part_fields::lacks(p, &self.pieces)
                .iter()
                .any(ew_derive::part_fields::Lack::is_warning)
        })
    }

    /// Whether the words typed in the list's search find the row (a blank text finds every row): a row with a part as a
    /// part held is found, a refused one by its number and its description.
    pub fn found_by(&self, typed: &str) -> bool {
        let typed = typed.trim();
        match &self.part {
            Some(part) => crate::part_offers::held_rank(typed, part, &self.maker, false).is_some(),
            None => {
                typed.is_empty()
                    || ew_mltext::found(typed, [self.number.as_str(), &self.description]).is_some()
            }
        }
    }

    /// The cells the row leaves out ([`SetRow::left_out`]) in the words of `lang` (`en-GB` or `nl-NL`), one sentence each.
    pub fn left_out_said(&self, lang: &str) -> Vec<String> {
        self.left_out
            .iter()
            .map(|say| crate::import::said(say, lang))
            .collect()
    }

    /// What became of the part's pieces and pins ([`SetRow::laid`]) in the words of `lang`, one sentence each.
    pub fn laid_said(&self, lang: &str) -> Vec<String> {
        self.laid
            .iter()
            .map(|say| crate::import::said(say, lang))
            .collect()
    }

    /// The file's notes on the row's part ([`SetRow::notes`]) in the words of `lang`, one sentence each.
    pub fn notes_said(&self, lang: &str) -> Vec<RowNote> {
        (self.notes.iter())
            .map(|(severity, say)| RowNote {
                warns: *severity != crate::import::Severity::Info,
                alike: format!(
                    "{} {:?}",
                    say.kind,
                    say.args.iter().filter(|(n, _)| *n != "part").collect::<Vec<_>>()
                ),
                documents: match say.arg("count") {
                    Some(ew_interop_api::Arg::Number(n)) if say.kind == "eplan-part-documents" => {
                        usize::try_from(*n).ok()
                    }
                    _ => None,
                },
                said: crate::import::said(say, lang),
            })
            .collect()
    }
}

/// A note of a row in words, and what tells it apart from another row's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowNote {
    /// Whether it warns: something is left out, or to be checked.
    pub warns: bool,
    /// The same for two rows whose notes differ in the part they name alone.
    pub alike: String,
    /// How many documents it says the part brings.
    pub documents: Option<usize>,
    /// Its sentence.
    pub said: String,
}

/// A sentence of What was read about a file of a set, or about its report.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileLine {
    /// What it says.
    pub kind: FileLineKind,
    /// The file it is of, where several were chosen; a file not read is named in its sentence.
    pub file: Option<String>,
    /// Its sentence.
    pub said: String,
}

/// What a [`FileLine`] says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileLineKind {
    /// A chosen file is not read.
    NotRead,
    /// How many parts a file holds.
    Holds(usize),
    /// What a file holds that is not read.
    LeftOut,
    /// How many findings of a file the report does not list.
    NotListed,
}

/// Where a set came from, to read again when it is saved.
#[derive(Clone, Debug)]
enum SetSource {
    /// A table and its column map.
    Table { input: ImportInput, map: ColumnMap },
    /// An EPLAN parts file (an EDZ or a parts XML) and the function definitions it maps to.
    Eplan { input: ImportInput, fndefs: FndefMap },
    /// Several EPLAN parts files read as one set: their paths, the names of the files of another kind chosen with them,
    /// and what each gave. Their bytes are read again when the set is saved, not held meanwhile.
    EplanFiles {
        paths: Vec<PathBuf>,
        alone: Vec<String>,
        fndefs: FndefMap,
        gave: Vec<FileGave>,
    },
}

/// The set an import brought (doc 07 §5.9): its rows and the read they come from. Saved by [`Session::save_set`].
#[derive(Clone, Debug)]
pub struct PartsSet {
    /// The file's name (never its path).
    pub file: String,
    /// The rows, in the file's order.
    pub rows: Vec<SetRow>,
    /// The read: the parts, the manufacturers and the report.
    pub import: PartsImport,
    source: SetSource,
}

/// Two sets are the same when they are of one file with the same rows (what the place shows).
impl PartialEq for PartsSet {
    fn eq(&self, other: &PartsSet) -> bool {
        self.file == other.file && self.rows == other.rows
    }
}

impl PartsSet {
    /// What the read says of its files, a sentence of `lang` each: what an EPLAN file leaves out of itself as a whole
    /// (a document no part of it names, the files it does not read) and how many findings of a file the report does not
    /// list. Of several files also what each gave, the files not read first.
    pub fn file_said(&self, lang: &str) -> Vec<FileLine> {
        let line = |kind, file: Option<&str>, said: String| FileLine {
            kind,
            file: file.map(str::to_owned),
            said,
        };
        let whole = |e: &&crate::import::ReportEntry| {
            e.location
                .as_ref()
                .is_none_or(|l| l.line.is_none() && l.member.is_none())
        };
        let entries = || self.import.report.entries.iter();
        let mut out: Vec<FileLine> = match &self.source {
            SetSource::Table { .. } => Vec::new(),
            SetSource::Eplan { .. } => entries()
                .filter(|e| e.code == crate::import::Code::DROPPED_BY_DESIGN)
                .filter(|e| e.location.as_ref().is_none_or(|l| l.line.is_none()))
                .map(|e| line(FileLineKind::LeftOut, None, crate::import::said(&e.say, lang)))
                .collect(),
            SetSource::EplanFiles { gave, .. } => (gave.iter())
                .flat_map(|g| match g {
                    FileGave::Nothing(why) => {
                        let why = crate::import::text_in(why, lang);
                        vec![line(FileLineKind::NotRead, None, why)]
                    }
                    FileGave::Parts {
                        name,
                        holds: (parts, holds),
                        left_out,
                        ..
                    } => std::iter::once((FileLineKind::Holds(*parts), holds))
                        .chain(left_out.iter().map(|t| (FileLineKind::LeftOut, t)))
                        .map(|(kind, t)| line(kind, Some(name), crate::import::text_in(t, lang)))
                        .collect(),
                })
                .collect(),
        };
        let several = matches!(self.source, SetSource::EplanFiles { .. });
        out.extend(
            entries()
                .filter(|e| e.code == crate::import::Code::LIMIT)
                .filter(whole)
                .map(|e| {
                    let file = e.location.as_ref().filter(|_| several).map(|l| l.file.as_str());
                    line(FileLineKind::NotListed, file, crate::import::said(&e.say, lang))
                }),
        );
        out
    }

    /// Of a set of several files, the file the row at `line` came from and its row there; `None` for a set of one.
    pub fn file_of(&self, line: u32) -> Option<(&str, u32)> {
        let SetSource::EplanFiles { gave, .. } = &self.source else {
            return None;
        };
        gave.iter().find_map(|g| match g {
            FileGave::Parts {
                name,
                lines: (before, last),
                ..
            } if *before < line && line <= *last => Some((name.as_str(), line - before)),
            _ => None,
        })
    }

    /// How many of the files chosen for a set of several were read; `None` for a set of one file.
    pub fn read_count(&self) -> Option<usize> {
        match &self.source {
            SetSource::EplanFiles { gave, .. } => Some(
                gave.iter()
                    .filter(|g| matches!(g, FileGave::Parts { .. }))
                    .count(),
            ),
            _ => None,
        }
    }

    /// How many files were chosen for a set of several; `None` for a set of one file.
    pub fn file_count(&self) -> Option<usize> {
        match &self.source {
            SetSource::EplanFiles { paths, alone, .. } => Some(paths.len() + alone.len()),
            _ => None,
        }
    }

    /// That rows above the column names were not read, in a sentence of `lang`; `None` where the names head the file.
    pub fn above_said(&self, lang: &str) -> Option<String> {
        (self.import.report.entries.iter())
            .find(|e| e.say.kind == "table-rows-above")
            .map(|e| crate::import::said(&e.say, lang))
    }

    /// How many rows are new, changed, the same (repeats counted with them) and refused.
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let mut c = (0, 0, 0, 0);
        for r in &self.rows {
            match r.status {
                SetStatus::New => c.0 += 1,
                SetStatus::Changed => c.1 += 1,
                SetStatus::Same | SetStatus::Repeats(_) => c.2 += 1,
                SetStatus::Refused(_) => c.3 += 1,
            }
        }
        c
    }
}

/// What a set reads of the registry: My parts (its ID, none before it is made), the manufacturer master, the
/// libraries it shares manufacturers with, and the parts it holds by the item ID an import mints for their maker and
/// number, so that a part made by hand is found as an imported one is. Taken on the thread that holds the registry; an
/// EPLAN file is read against it on another ([`SetTarget::read_eplan`]).
#[derive(Clone, Debug)]
pub struct SetTarget {
    library: Uuid,
    master: Vec<LibCopy<Manufacturer>>,
    shared: Vec<Uuid>,
    functions: Functions,
    held: BTreeMap<Uuid, LibCopy<Part>>,
}

impl SetTarget {
    /// The registry's part for a set read against My parts.
    pub fn of(reg: &library::Registry) -> SetTarget {
        let library = crate::eplan::find_user_parts_library(reg).unwrap_or_else(Uuid::nil);
        let master = manufacturer_master(reg);
        let parts = if library.is_nil() {
            Vec::new()
        } else {
            reg.documents(library, Kind::Part)
        };
        let parts = parts.into_iter().filter_map(|d| match d {
            LibDocument::Part(p) => Some(p),
            _ => None,
        });
        let held = crate::catalog::by_maker_and_number(library, parts, |r| crate::catalog::maker_key(reg, r));
        SetTarget {
            library,
            shared: if library.is_nil() {
                Vec::new()
            } else {
                reg.depends(library)
            },
            master,
            functions: Functions::of(reg, held.values().map(|h| &h.item)),
            held,
        }
    }

    /// The target of the importer's placer over this part of the registry.
    fn target<'a>(
        &'a self,
        existing: &'a dyn Fn(Uuid) -> Option<LibCopy<Part>>,
        limits: Limits,
    ) -> CatalogTarget<'a> {
        CatalogTarget {
            library: self.library,
            as_of: None,
            bump: true,
            limits,
            existing,
            local_manufacturers: true,
            shared: &self.shared,
        }
    }

    /// Reads an EPLAN parts file against this part of the registry (no session: a job's thread).
    ///
    /// # Errors
    ///
    /// The front door's refusal of a file refused as a whole or an importer that panicked.
    pub fn read_eplan(
        &self,
        input: &ImportInput,
        fndefs: &FndefMap,
    ) -> Result<PartsImport, crate::import::Refusal> {
        let held = |item| self.held.get(&item).cloned();
        let target = self.target(&held, Limits::default());
        let sizes = [input.bytes().len() as u64];
        crate::import::front_door(input.name(), &sizes, &target.limits, None, || {
            crate::eplan::parts_import(
                input,
                fndefs,
                &self.master,
                &target,
                &self.functions.lay(Word::File),
            )
        })
    }

    /// Reads several EPLAN parts files against this part of the registry, their parts together
    /// ([`crate::eplan::FilesRead`]), for a set to show: no document's bytes come with it. `alone` as there; `paths` is
    /// taken one file at a time, so that a caller can end it between two.
    ///
    /// # Errors
    ///
    /// [`crate::import::Refusal`] where placing the parts panicked.
    pub fn read_eplan_files<'p>(
        &self,
        paths: impl IntoIterator<Item = &'p PathBuf>,
        alone: &[String],
        fndefs: &FndefMap,
    ) -> Result<FilesRead, crate::import::Refusal> {
        self.files_read(paths, alone, fndefs, false)
    }

    /// [`Self::read_eplan_files`], with the documents' bytes where `keep`.
    fn files_read<'p>(
        &self,
        paths: impl IntoIterator<Item = &'p PathBuf>,
        alone: &[String],
        fndefs: &FndefMap,
        keep: bool,
    ) -> Result<FilesRead, crate::import::Refusal> {
        let held = |item| self.held.get(&item).cloned();
        let target = self.target(&held, Limits::default());
        crate::eplan::parts_import_files(
            paths,
            alone,
            fndefs,
            &self.master,
            &target,
            &self.functions.lay(Word::File),
            keep,
        )
    }
}

impl Session {
    /// The set of a table read through `map` against My parts (doc 07 §5.9), each row's part built on its sheet.
    ///
    /// # Errors
    ///
    /// [`CatalogError`] for a table refused as a whole or an importer that panicked.
    pub fn table_set(&self, input: &ImportInput, map: &ColumnMap) -> Result<PartsSet, CatalogError> {
        let at = SetTarget::of(self.libraries());
        let (import, host, likes) = self.read_table(&at, input, map)?;
        Ok(self.set_of(
            input.name(),
            import,
            (&host, &likes),
            SetSource::Table {
                input: input.clone(),
                map: map.clone(),
            },
        ))
    }

    /// The set of an EPLAN parts file read against My parts ([`SetTarget::read_eplan`] on a job's thread): its rows.
    pub fn eplan_set(&self, input: &ImportInput, fndefs: &FndefMap, import: PartsImport) -> PartsSet {
        self.set_of(
            input.name(),
            import,
            (&[], &[]),
            SetSource::Eplan {
                input: input.clone(),
                fndefs: fndefs.clone(),
            },
        )
    }

    /// Reads a table against `at`, each row's part built on its sheet; the sheet's refusals in the order the rows were
    /// refused for them.
    fn read_table(
        &self,
        at: &SetTarget,
        input: &ImportInput,
        map: &ColumnMap,
    ) -> Result<(PartsImport, Vec<HostRow>, Vec<String>), CatalogError> {
        let headers: BTreeMap<Member, String> =
            map.columns().map(|(m, h)| (m.clone(), h.to_owned())).collect();
        let host: RefCell<Vec<HostRow>> = RefCell::new(Vec::new());
        let likes_unused: RefCell<Vec<String>> = RefCell::new(Vec::new());
        let refuse = |why: SetRefusal| {
            let say = match &why {
                SetRefusal::Field { column, why } => CatalogSay::RejectFieldRefused {
                    column: ew_interop_api::Datum::from_file(match (column, why.as_ref()) {
                        (Some(header), _) => header.as_str(),
                        (None, PartDraftError::Field(m)) => m.field.as_str(),
                        (None, _) => "part",
                    }),
                },
                SetRefusal::Like(n) => CatalogSay::RejectLikeUnknown {
                    part: ew_interop_api::Datum::from_file(n.as_str()),
                },
                SetRefusal::LikeSeveral { number, makers } => CatalogSay::RejectLikeSeveral {
                    part: ew_interop_api::Datum::from_file(number.as_str()),
                    makers: ew_interop_api::Datum::from_file(makers.join(", ")),
                },
                SetRefusal::NotHis { number, .. } => CatalogSay::RejectNotHis {
                    number: ew_interop_api::Datum::from_file(number.as_str()),
                },
                SetRefusal::Read(r) => r.say(),
            };
            host.borrow_mut().push(HostRow::Refused(why));
            say
        };
        let build = |texts: &BTreeMap<Member, String>, held: Option<&LibCopy<Part>>| {
            let text = |m: &str| texts.get(&Member::field(m)).map_or("", String::as_str);
            if held.is_some() && texts.contains_key(&Member::Like) {
                likes_unused
                    .borrow_mut()
                    .push(text("part_number").trim().to_owned());
            }
            // A row of a part he can read that is not his: the same, or refused with the way in.
            if held.is_none()
                && let Some((other, lives, in_project)) =
                    self.part_by_maker_number(text("manufacturer"), text("part_number"))
                && lives != crate::parts::Lives::Mine
            {
                if self.row_reads_as(texts, &other, in_project) {
                    host.borrow_mut()
                        .push(HostRow::Same(Box::new(other.item.clone())));
                    return Err(CatalogSay::RejectSameAsReadable);
                }
                return Err(refuse(SetRefusal::NotHis {
                    number: other.item.part_number.as_str().to_owned(),
                    lives,
                }));
            }
            self.row_part(texts, held, &headers)
                .map(|(part, left_out)| Built { part, left_out })
                .map_err(refuse)
        };
        let build: &Build<'_> = &build;
        let held = |item| at.held.get(&item).cloned();
        let target = at.target(&held, table_limits());
        let sizes = [input.bytes().len() as u64];
        let import = crate::import::front_door(input.name(), &sizes, &target.limits, None, || {
            ew_import_catalog::parse_parts_built(
                input,
                map,
                &at.master,
                &target,
                &at.functions.lay(Word::Table),
                Some(build),
            )
        })?;
        Ok((import, host.into_inner(), likes_unused.into_inner()))
    }

    /// The part a table's row makes (module documentation): its texts typed into the sheet of the part it lays over;
    /// its JSON form with the filled cells it leaves out, or why not.
    fn row_part(
        &self,
        texts: &BTreeMap<Member, String>,
        held: Option<&LibCopy<Part>>,
        headers: &BTreeMap<Member, String>,
    ) -> Result<(Map<String, Value>, Vec<CatalogSay>), SetRefusal> {
        let q = self.query();
        let column = |m: &Member| headers.get(m).cloned().unwrap_or_else(|| m.name());
        let refused = |m: &Member, why: PartDraftError| SetRefusal::Field {
            column: headers.get(m).cloned(),
            why: Box::new(why),
        };
        // The kind as a table spells it: any case, spaces or `-` for `_`.
        let kind = texts
            .get(&Member::field("kind"))
            .map(|t| t.trim().to_lowercase().replace([' ', '-'], "_"))
            .filter(|t| !t.is_empty());
        let mut sheet: PartSheet = match (held, texts.get(&Member::Like)) {
            (Some(h), _) => self.unheld_draft(&q, h.clone()),
            (None, Some(number)) => {
                let c = self.part_named(number)?;
                let liked = self
                    .library_part_draft(c.library_id.as_uuid(), c.item_id.as_uuid())
                    .map_err(|_| SetRefusal::Like(number.clone()))?;
                self.new_part_draft_copying(&liked)
                    .map_err(|e| refused(&Member::Like, e))?
            }
            (None, None) => {
                let start = kind.as_deref().and_then(|k| {
                    crate::parts::STARTS
                        .iter()
                        .find(|s| s.card.is_some() && s.presets.first() == Some(&("kind", k)))
                });
                match start {
                    Some(s) => self.start_sheet(s),
                    None => self.new_part_draft(),
                }
                .map_err(|e| refused(&Member::field("kind"), e))?
            }
        };
        if let Some(k) = &kind {
            self.set_draft_field(&mut sheet, "kind", k)
                .map_err(|e| refused(&Member::field("kind"), e))?;
        }
        // What the row's kind has, by the part it lays over with the kind its sheet now names (the sheet's part does
        // not read before its maker and number are typed).
        let mut shape = sheet.original.clone();
        if let Ok(k) = serde_json::from_value(Value::String(sheet.text("kind").to_owned())) {
            shape.kind = k;
        }
        // A cable's cores: a count gives that many numbered cores of the cross-section's column, else of the part it is
        // like, as the sheet's Cores form makes them ("Cores: n, Named: Numbers"). An empty count, or the count of the
        // cores it has already, leaves the cores as they are.
        let cable = shape.kind == ew_schema::PartKind::Cable;
        let cell = |m: &str| {
            texts
                .get(&Member::field(m))
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
        };
        let (count, csa) = (cell(CABLE_CORES[0]), cell(CABLE_CORES[1]));
        let as_it_is = (held.is_some() || texts.contains_key(&Member::Like))
            && count.is_some_and(|n| n == sheet.text("cable.cores").trim());
        if cable
            && !as_it_is
            && let Some(n) = count
        {
            let (cores, size) = (Member::field(CABLE_CORES[0]), Member::field(CABLE_CORES[1]));
            // Neither the row nor the part it is like gives them a size: the column that would is named.
            if csa.is_none() && sheet.cable.size().is_none() {
                let column = if headers.contains_key(&size) {
                    &size
                } else {
                    &cores
                };
                let member = ew_derive::part_fields::member_text(&size.name(), "");
                return Err(refused(
                    column,
                    PartDraftError::Field(DraftMessage {
                        field: "cable.csa".to_owned(),
                        text: text!("error-cable-row-no-size", n, member),
                    }),
                ));
            }
            for (f, v) in [
                ("cable.marking", "numbers"),
                ("cable.pe", "false"),
                ("cable.shield", "false"),
                ("cable.cores", n),
            ] {
                self.set_file_cell(&mut sheet, f, v)
                    .map_err(|e| refused(&cores, e))?;
            }
        }
        if cable && let Some(c) = csa {
            self.set_file_cell(&mut sheet, "cable.csa", c)
                .map_err(|e| refused(&Member::field(CABLE_CORES[1]), e))?;
        }
        // A filled cell the part does not hold is said of the row, never dropped without a word: a field the row's
        // kind has not, and a cell that another column of the row wins over. (An empty cell is no cell: a table made for
        // several kinds of part has such cells by nature, and the reader keeps none.)
        let mut left_out: Vec<CatalogSay> = Vec::new();
        let no_field = |m: &Member, text: &str| CatalogSay::CellNoField {
            column: Datum::from_file(column(m)),
            value: Datum::from_file(text),
            member: PartMember::of(m),
        };
        if !cable {
            for f in CABLE_CORES {
                let m = Member::field(f);
                if let Some(text) = texts.get(&m) {
                    left_out.push(no_field(&m, text));
                }
            }
        }
        // The field of the sheet each cell goes to; typed below, once the winner of each field is known.
        let mut targets: Vec<(String, &Member, &String)> = Vec::new();
        for (m, text) in texts {
            let field = match m {
                Member::Field(f) if f == "kind" => continue,
                Member::Field(f) if CABLE_CORES.contains(&f.as_str()) || f == DATASHEET => continue,
                // A cable's outer diameter is typed into its Cores form.
                Member::Field(f) if cable && f == OUTER_DIAMETER => "cable.diameter".to_owned(),
                // A held part keeps its maker and its number: they are what found it.
                Member::Field(f) if held.is_some() && (f == "manufacturer" || f == "part_number") => continue,
                Member::Field(f) if SHARED_SIZES.contains(&f.as_str()) => {
                    match shared_size(f, &shape, &sheet.fndefs) {
                        Some(path) => path,
                        None => {
                            left_out.push(no_field(m, text));
                            continue;
                        }
                    }
                }
                Member::Field(f) => {
                    // A field the row's kind has not is no value of its part: the kind by its pieces too (a cylinder
                    // of his own lists no category).
                    if ew_derive::part_fields::field(f).is_some_and(|d| !d.has.holds(&shape, &sheet.fndefs)) {
                        left_out.push(no_field(m, text));
                        continue;
                    }
                    f.clone()
                }
                Member::TechData(key) => format!("tech:{key}"),
                Member::Description(_) | Member::FreeProp(_) | Member::Like => continue,
            };
            targets.push((field, m, text));
        }
        // Where several cells go to one field the last wins, and only the winner is typed: a cell that is left out can
        // never refuse its row. Two cells of one value lose nothing, and say nothing.
        let winner: BTreeMap<&str, usize> = targets
            .iter()
            .enumerate()
            .map(|(i, (field, _, _))| (field.as_str(), i))
            .collect();
        for (i, (field, m, text)) in targets.iter().enumerate() {
            let won = winner[field.as_str()];
            if won != i {
                let (_, other, other_text) = &targets[won];
                if other_text != text {
                    left_out.push(CatalogSay::CellSameField {
                        column: Datum::from_file(column(m)),
                        value: Datum::from_file(text),
                        member: PartMember::of(*m),
                        other: Datum::from_file(column(other)),
                    });
                }
                continue;
            }
            self.set_file_cell(&mut sheet, field, text)
                .map_err(|e| refused(m, e))?;
        }
        // A cable by the metre is not pre-assembled: the row's tick gave way to its unit (doc 08 §7.3).
        let (tick, unit) = (Member::field(PRE_ASSEMBLED), Member::field("unit"));
        if sheet.tick_and_unit() == Some(TickAndUnit::TickOff)
            && let Some(text) = texts.get(&tick)
        {
            left_out.push(CatalogSay::CellTickByMetre {
                column: Datum::from_file(column(&tick)),
                value: Datum::from_file(text),
                other: Datum::from_file(column(&unit)),
            });
        }
        let mut part = self.sectioned_item(&sheet).map_err(|e| {
            let m = match &e {
                PartDraftError::Field(msg) => texts
                    .keys()
                    .find(|m| m.name() == msg.field)
                    .cloned()
                    .unwrap_or_else(|| Member::field(&msg.field)),
                PartDraftError::Refused(_) | PartDraftError::Command(_) => Member::field("part"),
            };
            refused(&m, e)
        })?;
        // The row's descriptions, a column per language.
        let described: Vec<(Option<LangTag>, &str)> = texts
            .iter()
            .filter_map(|(m, t)| match m {
                Member::Description(lang) => {
                    Some((Some(lang.parse().expect("a map's language")), t.as_str()))
                }
                _ => None,
            })
            .collect();
        part.description = self.described(&part.description, sheet.new, &described);
        // The datasheet's web address: of the part's datasheet by address where it has one, else a new one.
        let datasheet = Member::field(DATASHEET);
        if let Some(url) = (texts.get(&datasheet))
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
        {
            if let Some(cause) = ew_schema::web_address_cause(url) {
                let text = match cause {
                    ew_schema::ValueCause::WebAddressUser => text!("error-part-document-user"),
                    _ => text!("error-datasheet-not-web"),
                };
                return Err(refused(
                    &datasheet,
                    PartDraftError::Field(DraftMessage {
                        field: DATASHEET.to_owned(),
                        text,
                    }),
                ));
            }
            let held =
                (part.documents.iter_mut()).find(|d| d.kind == DocumentKind::Datasheet && d.url.is_some());
            match held {
                Some(d) => d.url = Some(url.to_owned()),
                None => part.documents.push(PartDocument {
                    title: "Datasheet".to_owned(),
                    kind: DocumentKind::Datasheet,
                    file: None,
                    url: Some(url.to_owned()),
                    extra: Default::default(),
                }),
            }
        }
        let mut json = serde_json::to_value(&part).expect("a part has a JSON form");
        // A new cable a row gives no cores has none: the form's three cores are the window's start, not the row's.
        if cable
            && count.is_none()
            && held.is_none()
            && !texts.contains_key(&Member::Like)
            && let Some(sections) = json.get_mut("sections").and_then(Value::as_object_mut)
        {
            sections.remove("cable_cores");
        }
        // Free properties, kept as text.
        let free: Vec<Value> = texts
            .iter()
            .filter_map(|(m, t)| match m {
                Member::FreeProp(key) => Some(serde_json::json!({"key": key, "value": t})),
                _ => None,
            })
            .collect();
        if !free.is_empty() {
            let mut held_free: Vec<Value> = json
                .get("free_props")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for f in free {
                held_free.retain(|h| h.get("key") != f.get("key"));
                held_free.push(f);
            }
            json["free_props"] = Value::Array(held_free);
        }
        match json {
            Value::Object(o) => Ok((o, left_out)),
            _ => unreachable!("a part's JSON form is an object"),
        }
    }

    /// Types the cell `text` of a parts table into field `field` of `sheet`. Nobody typed a file's cell, so either mark
    /// can group thousands, as for Import table… (doc 16 §6.3). Where a number of the cell reads two ways and the field
    /// does not take the cell from a writer of each decimal mark, it is refused with both readings, in the project's
    /// mark.
    fn set_file_cell(&self, sheet: &mut PartSheet, field: &str, text: &str) -> Result<(), PartDraftError> {
        if let Err(two) = asked_of_a_file(text, self.decimal_comma()) {
            // Tried on a copy: the field's own reader says whether it reads a number there.
            let [point, comma] = [false, true].map(|comma| {
                let mut trial = sheet.clone();
                trial.comma = Some(comma);
                self.set_draft_field(&mut trial, field, text).is_ok()
            });
            if !(point && comma) {
                return Err(PartDraftError::Field(DraftMessage {
                    field: field.to_owned(),
                    text: two.why(text),
                }));
            }
        }
        self.set_draft_field(sheet, field, text)
    }

    /// Whether every cell of a row reads as the table Export writes of part `other` (held by the project where
    /// `in_project`) reads it: the row is that part, unchanged.
    fn row_reads_as(
        &self,
        texts: &BTreeMap<Member, String>,
        other: &LibCopy<Part>,
        in_project: bool,
    ) -> bool {
        let sheet = if in_project {
            self.part_draft(other.id.as_uuid()).ok()
        } else {
            self.library_part_draft(other.library_id.as_uuid(), other.item_id.as_uuid())
                .ok()
        };
        let Some(sheet) = sheet else {
            return false;
        };
        let columns = crate::parts_many::table_columns(std::slice::from_ref(&sheet));
        let kind = |t: &str| t.trim().to_lowercase().replace([' ', '-'], "_");
        texts.iter().all(|(m, t)| match m {
            Member::Like => true,
            Member::Description(lang) => {
                let held = match serde_json::to_value(&other.item.description) {
                    Ok(Value::Object(o)) => o.get(lang).and_then(Value::as_str).map(str::to_owned),
                    Ok(Value::String(neutral)) => Some(neutral),
                    _ => None,
                };
                held.is_some_and(|h| h.trim() == t.trim())
            }
            _ => {
                let name = m.name();
                columns.iter().find(|(c, _)| *c == name).is_some_and(|(_, v)| {
                    let held = v.first().map_or("", |h| h.trim());
                    if name == "kind" {
                        kind(held) == kind(t)
                    } else {
                        held == t.trim()
                    }
                })
            }
        })
    }

    /// The part of maker `maker` (its key or its name, any case) and number `number` (as `pn_norm` reads it) he can read,
    /// the first of [`Session::parts_numbered`]: the one match of a row's part.
    pub(crate) fn part_by_maker_number(
        &self,
        maker: &str,
        number: &str,
    ) -> Option<(LibCopy<Part>, crate::parts::Lives, bool)> {
        (self.parts_numbered(&ew_interop_api::pn_norm(number)))
            .find(|(c, ..)| self.same_part([&c.item], number, maker).is_some())
    }

    /// The part a Like cell names: by its maker and its number ("Example FT-4"), else by its number, whoever makes it.
    ///
    /// # Errors
    ///
    /// [`SetRefusal::Like`] where he can read no such part, [`SetRefusal::LikeSeveral`] where several makers have the
    /// number.
    fn part_named(&self, text: &str) -> Result<LibCopy<Part>, SetRefusal> {
        let text = text.trim();
        let spaces = (text.char_indices()).filter(|(_, c)| c.is_whitespace());
        for (at, _) in spaces {
            if let Some((c, ..)) = self.part_by_maker_number(&text[..at], &text[at..]) {
                return Ok(c);
            }
        }
        let norm = ew_interop_api::pn_norm(text);
        let mut found = self.parts_numbered(&norm).map(|(c, ..)| c);
        let first = found.next().ok_or_else(|| SetRefusal::Like(text.to_owned()))?;
        let found: Vec<LibCopy<Part>> = found.collect();
        let makers = self.makers_of(
            std::iter::once(&first)
                .chain(&found)
                .map(|c| &c.item.manufacturer),
        );
        if makers.len() == 1 {
            return Ok(first);
        }
        Err(SetRefusal::LikeSeveral {
            number: text.to_owned(),
            makers,
        })
    }

    /// The makers `of` names, by name, each once, in the names' order: a number that several have names no one part.
    pub(crate) fn makers_of<'a>(&self, of: impl IntoIterator<Item = &'a ew_schema::LibRef>) -> Vec<String> {
        let mut makers: Vec<String> = Vec::new();
        for maker in of {
            let name = self.library_manufacturer(maker);
            if !(makers.iter()).any(|m| *m == name || self.names_maker(maker, m)) {
                makers.push(name);
            }
        }
        makers.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        makers
    }

    /// The parts he can read whose number `pn_norm` reads as `norm`: those of My parts first, then those the project
    /// holds, then those of the other libraries; each with where it lives and whether the project holds it.
    fn parts_numbered(&self, norm: &str) -> impl Iterator<Item = (LibCopy<Part>, crate::parts::Lives, bool)> {
        let reg = self.libraries();
        let mine = crate::eplan::find_user_parts_library(reg);
        let numbered =
            move |p: &Part| !norm.is_empty() && ew_interop_api::pn_norm(p.part_number.as_str()) == norm;
        let in_library = move |lib: Uuid| {
            (reg.documents(lib, Kind::Part).into_iter()).filter_map(move |d| match d {
                LibDocument::Part(c) if numbered(&c.item) => Some(c),
                _ => None,
            })
        };
        let of = |c: LibCopy<Part>, held: bool| {
            let lives = self.lives_in(c.library_id.as_uuid(), c.item_id.as_uuid());
            (c, lives, held)
        };
        let held: Vec<LibCopy<Part>> = (self.query().parts().iter())
            .filter(|(_, c)| numbered(&c.item))
            .map(|(_, c)| (**c).clone())
            .collect();
        (mine.into_iter().flat_map(in_library).map(move |c| of(c, false)))
            .chain(held.into_iter().map(move |c| of(c, true)))
            .chain(
                (reg.libraries().into_iter().map(|l| l.id))
                    .filter(move |l| Some(*l) != mine)
                    .flat_map(in_library)
                    .map(move |c| of(c, false)),
            )
    }

    /// The fields of a set's row as its sheet would read them (doc 07 §5.9, the row as it will be): each field typed or
    /// chosen that has a value, by its path, in the declaration's order, but the maker, the number, the description and
    /// the kind, which the row names already.
    pub fn set_row_texts(&self, part: &Part) -> Vec<(&'static str, String)> {
        use ew_derive::part_fields::Entry;
        let nil = Uuid::nil();
        let copy = LibCopy {
            id: ew_ids::Id::from_uuid(nil),
            v: 1,
            library_id: ew_ids::Id::from_uuid(nil),
            item_id: ew_ids::Id::from_uuid(nil),
            version: String::new(),
            sha256: ew_schema::Sha256([0; 32]),
            item: part.clone(),
        };
        let sheet = self.draft_of(&self.query(), copy, nil);
        ew_derive::part_fields::fields_shown(part, &sheet.fndefs, part)
            .into_iter()
            .filter(|f| f.entry == Entry::Field && !f.path.contains('['))
            .filter(|f| !matches!(f.path, "manufacturer" | "part_number" | "description" | "kind"))
            .filter_map(|f| {
                let field = match f.path.strip_prefix("tech_data.") {
                    Some(key) => format!("tech:{key}"),
                    None => f.path.to_owned(),
                };
                let text = sheet.text(&field).trim().to_owned();
                // A part is sold by the piece unless it says otherwise; a length reads with its unit.
                if text.is_empty() || (f.path == "unit" && text == "piece") {
                    return None;
                }
                let length = sheet
                    .row(f.path)
                    .is_some_and(|r| matches!(r.ty.inner(), crate::output::FieldType::Nm));
                Some((f.path, if length { format!("{text} mm") } else { text }))
            })
            .collect()
    }

    /// What the part `new` of an EPLAN file is where My parts does not hold it and he can read it elsewhere (only in this
    /// project, another library's) under one of the file's forms of its maker and number: the same, or not his to change,
    /// as a table's row of such a part is (doc 07 §5.9), so that one part never becomes two. `norms` are the numbers
    /// there are elsewhere.
    fn elsewhere(
        &self,
        (new, maker, forms): (&Part, &str, &[(String, String)]),
        norms: &std::collections::BTreeSet<String>,
    ) -> Option<HostRow> {
        let own = (
            maker.to_owned(),
            ew_interop_api::pn_norm(new.part_number.as_str()),
        );
        let (other, lives, _) = (forms.iter().chain([&own]))
            .filter(|(_, norm)| norms.contains(norm))
            .find_map(|(maker, norm)| self.part_by_maker_number(maker, norm))
            .filter(|(_, lives, _)| *lives != crate::parts::Lives::Mine)?;
        let functions = self.functions_of(&self.query(), [&other.item, new]);
        if put(Some(&other.item), new, Word::File, &[], &functions).part() == &other.item {
            return Some(HostRow::Same(Box::new(other.item)));
        }
        Some(HostRow::Refused(SetRefusal::NotHis {
            number: other.item.part_number.as_str().to_owned(),
            lives,
        }))
    }

    /// The set of several EPLAN parts files read as one against My parts ([`SetTarget::read_eplan_files`]), named
    /// `file`; `paths` and `alone` are what was read.
    pub fn eplan_files_set(
        &self,
        file: &str,
        paths: Vec<PathBuf>,
        alone: Vec<String>,
        fndefs: &FndefMap,
        read: FilesRead,
    ) -> PartsSet {
        let source = SetSource::EplanFiles {
            paths,
            alone,
            fndefs: fndefs.clone(),
            gave: read.files,
        };
        self.set_of(file, read.import, (&[], &[]), source)
    }

    /// The rows of `import`, the sheet's refusals (`refused`) given in order to the rows refused for them.
    fn set_of(
        &self,
        file: &str,
        mut import: PartsImport,
        (host, likes): (&[HostRow], &[String]),
        source: SetSource,
    ) -> PartsSet {
        // Read again at Save: no document's bytes are held while the set shows.
        import.files.clear();
        let reg = self.libraries();
        let q = self.query();
        let makers: BTreeMap<(Uuid, Uuid), String> = manufacturer_master(reg)
            .into_iter()
            .chain(import.manufacturers.iter().filter_map(|d| match d {
                LibDocument::Manufacturer(m) => Some(m.clone()),
                _ => None,
            }))
            .map(|m| {
                let name = ew_derive::printed_text(&q, &m.item.name).to_owned();
                let name = if name.is_empty() {
                    m.item.key.to_string()
                } else {
                    name
                };
                ((m.library_id.as_uuid(), m.item_id.as_uuid()), name)
            })
            .collect();
        let parts: BTreeMap<Uuid, &Part> = import
            .parts
            .iter()
            .filter_map(|d| match d {
                LibDocument::Part(p) => Some((p.item_id.as_uuid(), &p.item)),
                _ => None,
            })
            .collect();
        let maker_of = |p: &Part| {
            makers
                .get(&(p.manufacturer.library.as_uuid(), p.manufacturer.item.as_uuid()))
                .cloned()
                .unwrap_or_default()
        };
        // The numbers of the parts he can read, for the rows of an EPLAN file My parts does not hold.
        let norms: std::collections::BTreeSet<String> = match source {
            SetSource::Table { .. } => Default::default(),
            SetSource::Eplan { .. } | SetSource::EplanFiles { .. } => (reg.libraries().into_iter())
                .flat_map(|l| reg.documents(l.id, Kind::Part))
                .filter_map(|d| match d {
                    LibDocument::Part(p) => Some(p.item.part_number.to_string()),
                    _ => None,
                })
                .chain((q.parts().iter()).map(|(_, c)| c.item.part_number.to_string()))
                .map(|n| ew_interop_api::pn_norm(&n))
                .collect(),
        };
        let mut host = host.iter();
        let rows = import
            .rows
            .iter()
            .map(|r| {
                let mut part = r.item.and_then(|i| parts.get(&i)).map(|p| (*p).clone());
                let elsewhere = (part.as_ref())
                    .filter(|_| r.status == RowStatus::New)
                    .and_then(|p| {
                        let forms = r.item.and_then(|i| import.forms.get(&i));
                        self.elsewhere((p, &maker_of(p), forms.map_or(&[], Vec::as_slice)), &norms)
                    });
                let status = match &r.status {
                    RowStatus::New => match elsewhere {
                        None => SetStatus::New,
                        Some(HostRow::Same(p)) => {
                            part = Some(*p);
                            SetStatus::Same
                        }
                        Some(HostRow::Refused(why)) => {
                            part = None;
                            SetStatus::Refused(why)
                        }
                    },
                    RowStatus::Updated { .. } => SetStatus::Changed,
                    RowStatus::Unchanged => SetStatus::Same,
                    RowStatus::Duplicate { of_line } => SetStatus::Repeats(*of_line),
                    RowStatus::Rejected(said @ RowRefusal::Host(_)) => match host.next() {
                        Some(HostRow::Same(p)) => {
                            part = Some((**p).clone());
                            SetStatus::Same
                        }
                        Some(HostRow::Refused(why)) => SetStatus::Refused(why.clone()),
                        // A host refusal the build did not record: what it said of the row.
                        None => SetStatus::Refused(SetRefusal::Read(said.clone())),
                    },
                    RowStatus::Rejected(why) => SetStatus::Refused(SetRefusal::Read(why.clone())),
                };
                // A changed row's members that change: My parts' item beside the row's.
                let changes = match (
                    &status,
                    r.item.and_then(|i| {
                        import.parts.iter().find(|d| {
                            d.copy_meta().is_some()
                                && matches!(d, LibDocument::Part(p) if p.item_id.as_uuid() == i)
                        })
                    }),
                ) {
                    (SetStatus::Changed, Some(LibDocument::Part(new))) => {
                        let held = reg.resolve(&crate::part_offers::lib_ref(
                            new.library_id.as_uuid(),
                            new.item_id.as_uuid(),
                        ));
                        match held {
                            Ok(old @ LibDocument::Part(_)) => {
                                crate::classify_update(&old, &LibDocument::Part(new.clone())).fields
                            }
                            _ => Vec::new(),
                        }
                    }
                    _ => Vec::new(),
                };
                let maker = part.as_ref().map(maker_of).unwrap_or_default();
                SetRow {
                    line: r.line,
                    number: r.part_number.clone(),
                    maker,
                    // In English before the first of its languages, as the part chooser lists a part of a library
                    // (`ew_derive::text_in`): a maker's file can give two dozen.
                    description: part
                        .as_ref()
                        .map(|p| ew_derive::text_in(&p.description, None).to_owned())
                        .unwrap_or_default(),
                    kind: part
                        .as_ref()
                        .map(|p| crate::part_offers::kind_word(&p.kind))
                        .unwrap_or_default(),
                    like_unused: likes.iter().any(|n| *n == r.part_number.trim()),
                    left_out: r.left_out.clone(),
                    notes: (import.report.entries.iter())
                        .filter(|_| !matches!(source, SetSource::Table { .. }))
                        // A refused row says its reason and nothing more: nothing of it is saved.
                        .filter(|_| !matches!(status, SetStatus::Refused(_)))
                        .filter(|e| e.code != crate::import::Code::DROPPED_BY_DESIGN)
                        // What stays as made is a line of What changes.
                        .filter(|e| e.code != crate::import::Code::imp(211))
                        // Documents come with a part that is saved.
                        .filter(|e| {
                            e.code != crate::import::Code::imp(212)
                                || matches!(status, SetStatus::New | SetStatus::Changed)
                        })
                        .filter(|e| e.location.as_ref().and_then(|l| l.line) == Some(r.line))
                        .map(|e| (e.severity, e.say.clone()))
                        .collect(),
                    status,
                    pieces: (part.as_ref())
                        .map(|p| self.part_fndefs(&q, p))
                        .unwrap_or_default(),
                    part,
                    changes,
                    laid: [r.laid.clone(), r.stays.clone()].concat(),
                }
            })
            .collect();
        PartsSet {
            file: file.to_owned(),
            rows,
            import,
            source,
        }
    }

    /// Saves the set's new and changed parts into My parts (made where there is none), the file read again against My
    /// parts as it is now (doc 07 §5.9): the parts and the manufacturers they name, written in one write. Returns how
    /// many were new and how many changed.
    ///
    /// # Errors
    ///
    /// [`SetSaveError::Changed`] with the set as it reads now where it is not the set `set` shown (nothing written);
    /// [`SetSaveError::Catalog`] when My parts cannot be made or written, or the file no longer reads.
    pub fn save_set(&mut self, set: &PartsSet) -> Result<(usize, usize), SetSaveError> {
        let ids = self.ids();
        let lib = crate::eplan::user_parts_library(self.libraries_mut(), &ids)?;
        let at = SetTarget::of(self.libraries());
        let mut source = set.source.clone();
        let (mut import, host, likes) = match &mut source {
            SetSource::Table { input, map } => self.read_table(&at, input, map)?,
            SetSource::Eplan { input, fndefs } => (
                at.read_eplan(input, fndefs).map_err(CatalogError::from)?,
                Vec::new(),
                Vec::new(),
            ),
            SetSource::EplanFiles {
                paths,
                alone,
                fndefs,
                gave,
            } => {
                let read = at
                    .files_read(paths.iter(), alone, fndefs, true)
                    .map_err(CatalogError::from)?;
                *gave = read.files;
                (read.import, Vec::new(), Vec::new())
            }
        };
        // The documents' bytes go on to the write as they were read, past the set.
        let files = std::mem::take(&mut import.files);
        // What he looked at is what is written: where My parts changed since, the rows are judged anew and shown.
        let fresh = self.set_of(&set.file, import, (&host, &likes), source);
        if !fresh.judged_as(set) {
            return Err(SetSaveError::Changed(Box::new(fresh)));
        }
        let import = &fresh.import;
        let written: Vec<Uuid> = (import.rows.iter().zip(&fresh.rows))
            .filter(|(_, r)| matches!(r.status, SetStatus::New | SetStatus::Changed))
            .filter_map(|(r, _)| r.item)
            .collect();
        let parts: Vec<&LibDocument> = import
            .parts
            .iter()
            .filter(|d| matches!(d, LibDocument::Part(p) if written.contains(&p.item_id.as_uuid())))
            .collect();
        let named: Vec<(Uuid, Uuid)> = parts
            .iter()
            .filter_map(|d| match d {
                LibDocument::Part(p) => Some((
                    p.item.manufacturer.library.as_uuid(),
                    p.item.manufacturer.item.as_uuid(),
                )),
                _ => None,
            })
            .collect();
        let docs: Vec<LibDocument> = import
            .manufacturers
            .iter()
            .filter(|d| {
                matches!(d, LibDocument::Manufacturer(m)
                    if m.library_id.as_uuid() == lib && named.contains(&(lib, m.item_id.as_uuid())))
            })
            .chain(parts)
            .cloned()
            .collect();
        let (new, changed, ..) = fresh.counts();
        if !docs.is_empty() {
            crate::catalog::write_parts(self.libraries_mut(), lib, &docs, &files)
                .map_err(|e| SetSaveError::Catalog(CatalogError::Library(e)))?;
        }
        Ok((new, changed))
    }
}
