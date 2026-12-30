// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The doors of Parts (doc 07 §3.6, §5.9): `parts.import {path?}`, Import… of the place, goes on by what the file is.
//!
//! - **A table** (CSV or XLSX): its columns are mapped to the part's declared fields as the set's first step, the map
//!   pre-filled from the one saved for the file's source key (`<config dir>/imports/<key>.toml`), else from the headers
//!   that name a field by its words; `parts.map` changes the source key or a column's field, and the set follows at once.
//! - **An EPLAN parts file** (an EDZ, a ZIP or 7-Zip of one, a parts XML): the Data Portal terms notice first, once per
//!   session, for an EDZ; the file is read as a job.
//! - **An outline drawing** (DXF) on the Parts shelf: the open part's front outline (`parts.outline`).
//! - **A symbol file** on the Symbols shelf (a QElectroTech element, an EPLAN symbol file, a DXF drawing, a symbol's own
//!   JSON): its first drawing in the drawing, the file's others beside it, `index` taking another.
//!
//! What a table or a parts file brings is the set ([`ew_api::parts_set::PartsSet`]): the list's scope This import, each
//! row new, changed, the same or refused with why; Save writes its new and changed parts into My parts (the map saved
//! for the source then). With an EPLAN parts file, the copies the open project holds of its parts are offered an update
//! (`parts.import {update}`, the previewed `library.update`). File ▸ Import… goes on to here for a file of parts.
//!
//! The EPLAN report's column mapping card (a report becomes a project, no part) is the other user of the column map.

use std::path::{Path, PathBuf};

use ew_api::catalog;
use ew_api::eplan::{self, ReportTarget};
use ew_api::import::Said;
use ew_api::parts_set::{PartsSet, SetRefusal, SetStatus};
use serde_json::{Map, Value};

use super::State;
use crate::shell::parts_map::{MapColumn, MapKind, PartsMap};
use crate::shell::parts_place_state::{ImportSet, field_label};
use crate::shell::refusals::{catalog_error_text, catalog_error_words};
use crate::shell::table::list_param;
use crate::shell::whole::Area;
use crate::shell::{Dialog, EplanStep, Outcome, Prompt, failed, flag, string_param};
use crate::strings;
use crate::{count_key, key};

/// Why a row of the set makes no part, in words (the end of the sentence that names the row).
fn set_refusal_words(why: &SetRefusal) -> String {
    use ew_api::catalog::RowRefusal as R;
    match why {
        SetRefusal::Read(r) => match r {
            R::NoPartNumber => strings::text(key!("parts-set-no-number")).to_owned(),
            R::NoManufacturer => strings::text(key!("parts-set-no-maker")).to_owned(),
            R::ErrorCell { column, error } => strings::format(key!("parts-set-error-cell"), &[column, error]),
            R::Ambiguous { maker, keys } => {
                strings::format(key!("parts-set-maker-ambiguous"), &[maker, &keys.join(", ")])
            }
            R::MakerWithoutLetters(t) => strings::format(key!("parts-set-maker-letters"), &[t]),
            R::NumberWithoutLetters(t) => strings::format(key!("parts-set-number-letters"), &[t]),
            R::Repeats { line } => strings::format(key!("parts-set-repeats-other"), &[&line.to_string()]),
            R::NoNextVersion(version) => strings::format(key!("parts-set-no-version"), &[version]),
            // What the reader or the host said of the row (its column, its cell and why).
            R::Value(_) | R::Host(_) => ew_api::import::rejected_row_said(r, strings::rule_language()),
        },
        SetRefusal::Field { column, why } => {
            let said = super::part_dialog::draft_words(why);
            match (column, why.as_ref()) {
                (Some(column), _) => strings::format(key!("parts-set-field"), &[column, &said]),
                // A field the file has no column for, by its word.
                (None, ew_api::PartDraftError::Field(m)) => {
                    strings::format(key!("part-form-message"), &[&field_label(&m.field), &said])
                }
                (None, _) => said,
            }
        }
        SetRefusal::Like(number) => strings::format(key!("parts-set-like"), &[number]),
        SetRefusal::LikeSeveral { number, makers } => {
            let first = makers.first().map_or("", String::as_str);
            strings::format(
                key!("parts-set-like-several"),
                &[number, &makers.join(", "), &format!("{first} {number}")],
            )
        }
        // A part he can read that is not his: the way in, in the words of the sheet of several parts.
        SetRefusal::NotHis { number, lives } => match lives {
            ew_api::parts::Lives::NotMine { starter: true, .. } => {
                strings::format(key!("parts-set-starter"), &[number])
            }
            ew_api::parts::Lives::NotMine { library, .. } => {
                strings::format(key!("parts-set-library"), &[number, library])
            }
            _ => strings::text(key!("parts-set-here")).to_owned(),
        },
    }
}

/// A changed row's changes as the card of an update names them: each member's words, what it holds now and what it
/// will hold.
pub fn row_changes(row: &ew_api::parts_set::SetRow) -> Vec<(String, String, String)> {
    super::part_dialog::card_fields(None, &row.changes)
        .into_iter()
        .map(|(member, old, new)| {
            (
                strings::render(&member),
                strings::render(&old),
                strings::render(&new),
            )
        })
        .collect()
}

/// What the open project's copies keep where the file says otherwise and no row of the set says it already, a sentence
/// of What was read each: a piece with a wire at a pin it would lose is the project's alone.
pub fn project_stays(shown: &ImportSet) -> Vec<String> {
    let rows: Vec<String> = (shown.set.iter().flat_map(|s| &s.rows))
        .filter_map(row_sentence)
        .collect();
    (shown.stays.iter())
        .flat_map(|(number, lines)| lines.iter().map(move |l| (number, strings::render(l))))
        .filter(|(_, line)| !rows.iter().any(|r| r.contains(strings::without_stop(line))))
        .map(|(number, line)| strings::format(key!("parts-set-project-stays"), &[number, &line]))
        .collect()
}

/// What the file of the set holds that is not read, a sentence of What was read each (a document no part of an EDZ
/// names, the files of an EDZ that are no part data).
pub fn file_lines(shown: &ImportSet) -> Vec<String> {
    (shown.set.iter())
        .flat_map(|s| s.file_said(strings::rule_language()))
        .map(|said| format!("{}.", strings::without_stop(&strings::sentence_start(&said))))
        .collect()
}

/// What a row of the set is, in a sentence of What was read: refused with why, the same, a repeat, changed with its
/// fields, the cells of the file its part does not hold, and what a new or a changed row lacks that a list or a check
/// needs of it; `None` for a new row that lacks nothing of that.
pub fn row_sentence(row: &ew_api::parts_set::SetRow) -> Option<String> {
    let line = row.line.to_string();
    let base = row_status_sentence(row, &line);
    // An EPLAN file's notes on its part (where its pieces came from, what it comes in without), after its status.
    let notes = row.notes_said(strings::rule_language());
    let notes = (!notes.is_empty()).then(|| {
        strings::format(
            key!("parts-set-notes-line"),
            &[&line, &row.number, &ew_l10n::listed(&notes)],
        )
    });
    let base = match (base, notes) {
        (Some(b), Some(n)) => Some(format!("{b} {n}")),
        (b, n) => b.or(n),
    };
    // The cells of the file that its part does not hold, said rather than dropped: before the rest, which is long.
    let base = match (base, row_left_out_sentence(row, &line)) {
        (Some(b), Some(l)) => Some(format!("{b} {l}")),
        (b, l) => b.or(l),
    };
    // A part brought in without what a list or a check needs of it, said as its sheet says it.
    let base = match (base, row_lacks_sentence(row, &line)) {
        (Some(b), Some(l)) => Some(format!("{b} {l}")),
        (b, l) => b.or(l),
    };
    // A Like the row does not use, said rather than dropped.
    if !row.like_unused {
        return base;
    }
    let like = strings::format(key!("parts-set-like-unused"), &[&line, &row.number]);
    Some(base.map_or_else(|| like.clone(), |b| format!("{b} {like}")))
}

/// The filled cells of the file that a row's part does not hold (a field its kind has not, a cell another column wins
/// over), each as the import's report says it; `None` where the row leaves out none.
fn row_left_out_sentence(row: &ew_api::parts_set::SetRow, line: &str) -> Option<String> {
    let said = row.left_out_said(strings::rule_language());
    (!said.is_empty()).then(|| {
        strings::format(
            key!("parts-set-left-out-line"),
            &[line, &row.number, &ew_l10n::listed(&said)],
        )
    })
}

/// What a new or a changed row's part lacks that a list or a check cannot do without (the declaration's readers that
/// refuse the part or skip it, not those that take a default or only print), in its sheet's words; `None` where it
/// lacks nothing of that. A lack of no field (a sensor plugged only until its piece is chosen) is no field the file
/// could give: its note says it (EW-IMP-210).
fn row_lacks_sentence(row: &ew_api::parts_set::SetRow, line: &str) -> Option<String> {
    use ew_api::part_fields::Without;
    if !matches!(row.status, SetStatus::New | SetStatus::Changed) {
        return None;
    }
    let lacks: Vec<String> = ew_api::part_fields::lacks(row.part.as_ref()?, &row.pieces)
        .iter()
        .filter(|l| matches!(l.without, Without::Refused | Without::Skipped) && !l.fields.is_empty())
        .map(|l| strings::render(&l.text()))
        .collect();
    (!lacks.is_empty()).then(|| {
        strings::format(
            key!("parts-set-lacks-line"),
            &[line, &row.number, &lacks.join(" ")],
        )
    })
}

/// The sentence of a row by what it is: refused with why, the same, a repeat, changed with the fields it changes.
fn row_status_sentence(row: &ew_api::parts_set::SetRow, line: &str) -> Option<String> {
    let line = line.to_owned();
    match &row.status {
        SetStatus::Refused(why) => Some(strings::format(
            key!("parts-set-refused-line"),
            &[&line, &set_refusal_words(why)],
        )),
        SetStatus::Same => Some(strings::format(
            key!("parts-set-same-line"),
            &[&line, &row.number],
        )),
        SetStatus::Repeats(of) => Some(strings::format(
            key!("parts-set-repeats-line"),
            &[&line, &row.number, &of.to_string()],
        )),
        SetStatus::Changed => {
            let words: Vec<String> = row_changes(row).into_iter().map(|(w, _, _)| w).collect();
            Some(strings::format(
                key!("parts-set-changed-line"),
                &[&line, &row.number, &words.join(", ")],
            ))
        }
        SetStatus::New => None,
    }
}

/// Why a row of the set makes no part, in words, without the row's number (the list's second line); `None` for a row
/// that makes one.
pub fn row_reason(row: &ew_api::parts_set::SetRow) -> Option<String> {
    match &row.status {
        SetStatus::Refused(why) => Some(set_refusal_words(why)),
        _ => None,
    }
}

/// The chip of a row of the set: new, changed, the same, refused.
pub fn row_chip(status: &SetStatus) -> &'static str {
    strings::text(match status {
        SetStatus::New => key!("parts-set-chip-new"),
        SetStatus::Changed => key!("parts-set-chip-changed"),
        SetStatus::Same | SetStatus::Repeats(_) => key!("parts-set-chip-same"),
        SetStatus::Refused(_) => key!("parts-set-chip-refused"),
    })
}

use crate::shell::imports::{PartsImportKind, parts_import_kind};

impl Area<State> {
    /// The EPLAN report's column mapping card while it is open.
    pub fn parts_map(&self) -> Option<&PartsMap> {
        self.parts_map.as_ref()
    }

    /// The set an import brought into Parts, while it shows.
    pub fn import_set(&self) -> Option<&ImportSet> {
        self.parts_place.as_deref()?.set.as_deref()
    }

    /// `workshop.add_generic`: Add the generic stock (doc 07 §2.5): the starter's generic stock parts the
    /// project's workshop stock lacks join it after its own, one step; refused in words when it holds them all.
    pub(crate) fn act_workshop_add_generic(&mut self) -> Outcome {
        let Some(project) = &self.project else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let Some(cmd) = project.session.add_generic_stock_command() else {
            return Outcome::refused(key!("reason-workshop-generic-held"));
        };
        self.commit_stock(&cmd)
    }

    /// `parts.import {path?, paths?, index?, key?, discard?, terms?, update?}` (Import… of Parts; module
    /// documentation): the file at `path` goes on by what it is and where Parts stands (the Symbols shelf takes a symbol
    /// file); without `path` the window's file dialog asks. `paths` are several files chosen at once
    /// ([`Self::import_files`]). `index` takes another drawing of the symbol file in hand; `update` previews the update
    /// of the project's copies of an EPLAN set's parts.
    pub(crate) fn act_parts_import(&mut self, p: &Map<String, Value>) -> Outcome {
        if flag(p, "update") {
            return self.set_update();
        }
        if p.contains_key("index") {
            return self.act_symbol("candidate", p);
        }
        if let Some(mut paths) = or_return!(list_param(p, "paths")) {
            if paths.len() > 1 {
                return self.import_files(paths, p);
            }
            // One of them goes on as any file.
            let mut one = p.clone();
            one.remove("paths");
            one.extend(paths.pop().map(|path| ("path".to_owned(), Value::String(path))));
            return self.act_parts_import(&one);
        }
        // A symbol file: one only a symbol is read from, or one of the files both read (an EPLAN file, a DXF drawing)
        // on the drawing or the Symbols shelf. Its file dialog is the symbol files'.
        let extension = or_return!(string_param(p, "path")).map(|path| {
            std::path::Path::new(path)
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        });
        let drawing = self.symbol_editor().is_some()
            || self
                .parts_place
                .as_deref()
                .is_some_and(|place| place.shelf_symbols);
        // There a file of no kind, and none yet, is the symbol files' to ask for or refuse.
        let kind = (extension.as_deref())
            .and_then(|ext| parts_import_kind(ext, drawing))
            .or(drawing.then_some(PartsImportKind::Symbol));
        if kind == Some(PartsImportKind::Symbol) {
            // A drawing in hand with changes not saved: the window asks Save symbol, Discard or Cancel first, as every
            // way in that replaces it does.
            if let Some(out) = self.in_hand_asks("parts.import", p) {
                return out;
            }
            let mut q = p.clone();
            if let Some(path) = q.remove("path") {
                q.insert("file".to_owned(), path);
            }
            return self.act_symbol("open", &q);
        }
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => PathBuf::from(path),
            Ok(None) => return self.need_path("parts.import", Prompt::OpenPartsFile, "path", p),
        };
        let file = file_name(&path);
        match kind {
            Some(PartsImportKind::Table) => self.import_table(path, file, p),
            Some(PartsImportKind::Outline) => self.act_parts_outline(p),
            Some(PartsImportKind::EplanParts) => self.import_eplan_parts(Chosen::One(path), file, p),
            Some(PartsImportKind::Symbol) => unreachable!("handled above"),
            None => Outcome::refused(key!("reason-parts-import-kind")),
        }
    }

    /// The place shown for the set of the import `p`, in place of all that Parts holds, which is asked about first
    /// ([`Self::parts_ask`]). `None` where the import goes on.
    fn place_for_set(&mut self, p: &Map<String, Value>) -> Option<Outcome> {
        let asks = self.parts_ask("parts.import", p, true);
        if asks.is_none() {
            self.enter_place();
        }
        asks
    }

    /// A table: its columns and the set read through the map pre-filled for it.
    fn import_table(&mut self, path: PathBuf, file: String, p: &Map<String, Value>) -> Outcome {
        let limits = catalog::table_limits();
        let read = catalog::read_input(&path, &limits).map_err(|e| catalog_error_words(&e));
        let source = catalog::source_key_for(&file);
        // The header row of a list whose map is saved is the one that holds the map's headers.
        let saved =
            (self.config.config_dir.as_deref()).and_then(|dir| catalog::load_column_map(dir, &source).ok());
        let names: Vec<&str> = (saved.iter())
            .flat_map(|(map, _)| map.columns().map(|(_, header)| header))
            .collect();
        let (input, columns) = match read.and_then(|input| {
            catalog::table_columns(&input, None, catalog::TableKind::List, &names, &limits)
                .map(|c| (input, c))
                .map_err(|e| ew_api::import::refusal_said(&e, strings::rule_language()))
        }) {
            Ok(r) => r,
            Err(why) => return failed(key!("error-parts-import"), &[&why]),
        };
        if let Some(out) = self.place_for_set(p) {
            return out;
        }
        let mut map = PartsMap {
            kind: MapKind::Parts,
            source,
            file,
            path,
            saved: false,
            columns: columns
                .into_iter()
                .map(|c| MapColumn {
                    header: c.header,
                    sample: c.sample,
                    member: None,
                })
                .collect(),
            error: None,
        };
        let left_out = self.prefill(&mut map);
        self.read_set(input, map);
        if let Some(note) = left_out {
            self.notify(note, false);
        }
        Outcome::Done
    }

    /// The set of the table `input` read through `map`, shown in the place (an empty set under the mapping's refusal
    /// while the map is not usable).
    fn read_set(&mut self, input: catalog::ImportInput, mut map: PartsMap) {
        let set = match (map.column_map(), self.parts_session()) {
            (Ok(columns), Some(session)) => match session.table_set(&input, &columns) {
                Ok(set) => {
                    map.error = None;
                    Some(set)
                }
                Err(e) => {
                    map.error = Some(catalog_error_text(&e));
                    None
                }
            },
            (Err(e), _) => {
                map.error = Some(e);
                None
            }
            (Ok(_), None) => None,
        };
        self.show_set(set, Some(map), Some(input), None);
    }

    /// Shows the set in the place: the list on This import, the first row shown as it will be.
    fn show_set(
        &mut self,
        set: Option<PartsSet>,
        map: Option<PartsMap>,
        input: Option<catalog::ImportInput>,
        held: Option<catalog::PartsImport>,
    ) {
        let Some(place) = self.parts_place.as_deref_mut() else {
            return;
        };
        let keep_row = place.set.as_deref().and_then(|s| s.row);
        let rows = set.as_ref().map_or(0, |s| s.rows.len());
        let file = set
            .as_ref()
            .map(|s| s.file.clone())
            .or_else(|| map.as_ref().map(|m| m.file.clone()))
            .unwrap_or_default();
        place.sheet = None;
        place.many = None;
        place.asking = None;
        place.shelf_symbols = false;
        place.scope = ew_api::parts::PartScope::Import;
        place.set = Some(Box::new(ImportSet {
            file,
            row: keep_row.filter(|r| *r < rows).or((rows > 0).then_some(0)),
            set,
            map,
            input,
            copies: None,
            stays: Vec::new(),
            held,
            counted: None,
            texts: Vec::new(),
            ready: Vec::new(),
        }));
        self.count_set();
        self.parts_refresh();
        self.set_row_shown();
    }

    /// The copies the open project holds of an EPLAN set's parts, how many of them would change and what stays of
    /// them, counted as the set is read and again at each revision of the project (its own update applied, an Undo); none
    /// where no project is open.
    pub(in crate::shell) fn count_set(&mut self) {
        let Some(project) = &self.project else {
            // Close project leaves the set in Parts, on the libraries alone.
            if let Some(shown) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) {
                (shown.copies, shown.stays, shown.counted) = (None, Vec::new(), None);
            }
            return;
        };
        let at = Some((project.epoch, project.session.world().rev.0));
        let Some(held) = (self.import_set().filter(|s| s.counted != at)).and_then(|s| s.held.as_ref()) else {
            return;
        };
        let updates = project.session.update_parts_from_import(held).ok();
        let Some(shown) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) else {
            return;
        };
        shown.copies = updates.as_ref().and_then(|u| {
            let changed = u.plan.as_ref().map_or(0, |plan| plan.copies.len());
            (!u.matched.is_empty()).then_some((u.matched.len(), changed))
        });
        shown.stays = updates.map(|u| u.stays).unwrap_or_default();
        shown.counted = at;
    }

    /// The shown row of the set as its sheet reads it, and its Ready for.
    pub(super) fn set_row_shown(&mut self) {
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return;
        };
        let Some(shown) = place.set.as_deref_mut() else {
            return;
        };
        let part = (shown.shown()).and_then(|r| Some((r.part.clone()?, r.pieces.clone())));
        (shown.texts, shown.ready) = match part {
            Some((p, pieces)) => (
                session.set_row_texts(&p),
                ew_api::part_fields::ready_for(&p, &pieces),
            ),
            None => (Vec::new(), Vec::new()),
        };
    }

    /// Several files chosen at once (doc 07 §5.9): the EPLAN parts files among them read as one set; the others, whose
    /// import asks about each on its own, are said as not read.
    fn import_files(&mut self, paths: Vec<String>, p: &Map<String, Value>) -> Outcome {
        let (eplan, alone): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().map(PathBuf::from).partition(|path| {
                let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
                ext.and_then(|e| parts_import_kind(&e, false)) == Some(PartsImportKind::EplanParts)
            });
        let name = strings::format_count(count_key!("parts-set-files"), eplan.len() + alone.len());
        let alone = alone.iter().map(|path| file_name(path)).collect();
        self.import_eplan_parts(Chosen::Several(eplan, alone), name, p)
    }

    /// EPLAN parts files, `file` their name: the terms notice first for an EDZ, once per session; then they are read as
    /// a job against My parts, their set shown at the job's end.
    fn import_eplan_parts(&mut self, chosen: Chosen, file: String, p: &Map<String, Value>) -> Outcome {
        let terms = flag(p, "terms");
        // What the notice's Continue runs again: the first of the paths and the others.
        let mut asked: Vec<String> = match &chosen {
            Chosen::One(path) => vec![path.to_string_lossy().into_owned()],
            Chosen::Several(..) => list_param(p, "paths").ok().flatten().unwrap_or_default(),
        };
        let params = p.clone();
        // The notice's Continue: the notice closes as the file is read.
        if terms && matches!(self.dialog, Some(Dialog::ImportEplan { .. })) {
            self.dialog = None;
        }
        self.enter_place();
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let at = ew_api::parts_set::SetTarget::of(session.libraries());
        // The open project's copies of the file's parts: the file read for the project, as its update reads it.
        let project = self.project.as_ref().map(|p| p.session.eplan_parts_read(None));
        let terms_seen = self.import.edz_terms;
        let config_dir = self.config.config_dir.clone();
        let name = file.clone();
        self.start_read(&file, move |_| {
            let notice = |name: String, asked: &mut Vec<String>| {
                let path = if asked.is_empty() {
                    String::new()
                } else {
                    asked.remove(0)
                };
                let also = std::mem::take(asked);
                Area::<State>::later(move |s| {
                    s.open_dialog(Dialog::ImportEplan {
                        path,
                        also,
                        name,
                        step: EplanStep::Terms,
                    })
                })
            };
            let path = match chosen {
                Chosen::One(path) => path,
                Chosen::Several(paths, alone) => {
                    let edz = paths.iter().any(|path| eplan::is_edz_file(path));
                    if edz && !terms_seen && !terms {
                        return Ok(notice(name, &mut asked));
                    }
                    let read = eplan::fndef_map(config_dir.as_deref())
                        .map_err(|e| e.said(strings::rule_language()))
                        .and_then(|fndefs| {
                            let set = at
                                .read_eplan_files(&paths, &alone, &fndefs)
                                .map_err(|e| e.said(strings::rule_language()))?;
                            let held = project.and_then(|p| p.run_files(&paths, &fndefs).ok());
                            let read = Read::Several(paths, alone, set);
                            Ok(EplanRead { read, held, fndefs })
                        });
                    return Ok(Area::<State>::later(move |s| {
                        s.eplan_set_read(&name, edz && terms, read, &params)
                    }));
                }
            };
            let input = match catalog::read_input(&path, &catalog::table_limits()) {
                Ok(input) => input,
                // Over the input limit: the limit and what it counts, as every reader's is worded.
                Err(e @ catalog::CatalogError::Import(_)) => {
                    return Ok(Area::<State>::later(move |_| {
                        failed(key!("error-parts-import"), &[&catalog_error_words(&e)])
                    }));
                }
                Err(_) => {
                    return Ok(Area::<State>::later(move |_| {
                        failed(key!("error-import-read"), &[&name])
                    }));
                }
            };
            // The notice belongs to an EDZ whatever the file is called.
            let edz = eplan::is_edz(input.bytes());
            if edz && !terms_seen && !terms {
                return Ok(notice(name, &mut asked));
            }
            let read = eplan::fndef_map(config_dir.as_deref())
                .map_err(|e| e.said(strings::rule_language()))
                .and_then(|fndefs| {
                    let mut set = at
                        .read_eplan(&input, &fndefs)
                        .map_err(|e| e.said(strings::rule_language()))?;
                    // An EDZ is read only past the terms notice, which its report logs first (EW-IMP-201, doc 14 §5).
                    if edz {
                        set.report.entries.insert(0, eplan::terms_entry(input.name()));
                    }
                    let held = project.and_then(|p| p.run(&input, &fndefs).ok());
                    let read = Read::One(input, set);
                    Ok(EplanRead { read, held, fndefs })
                });
            Ok(Area::<State>::later(move |s| {
                s.eplan_set_read(&name, edz && terms, read, &params)
            }))
        })
    }

    /// The end of EPLAN parts files' read: their set in the place, with how many of its parts the open project holds a
    /// copy of and how many of those would change.
    fn eplan_set_read(
        &mut self,
        name: &str,
        terms: bool,
        read: Result<EplanRead, String>,
        p: &Map<String, Value>,
    ) -> Outcome {
        if terms {
            self.import.edz_terms = true;
        }
        let EplanRead { read, held, fndefs } = match read {
            Ok(r) => r,
            Err(why) => return self.import_failed(name, &why),
        };
        if let Some(out) = self.place_for_set(p) {
            return out;
        }
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let (set, input) = match read {
            Read::One(input, import) => (session.eplan_set(&input, &fndefs, import), Some(input)),
            Read::Several(paths, alone, files) => {
                (session.eplan_files_set(name, paths, alone, &fndefs, files), None)
            }
        };
        self.show_set(Some(set), None, input, held);
        Outcome::Done
    }

    /// `parts.import {update}`: the previewed update of the open project's copies of the EPLAN set's parts (FR-PRT-014),
    /// on the card beside the place; Apply commits it in one step.
    fn set_update(&mut self) -> Outcome {
        let Some(held) = self.import_set().and_then(|s| s.held.as_ref()) else {
            return Outcome::refused(key!("reason-no-import-set"));
        };
        let Some(project) = &self.project else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let plan = match project.session.update_parts_from_import(held) {
            Ok(u) => u.plan,
            Err(e) => return crate::shell::refusals::api_refusal(e),
        };
        let Some(plan) = plan else {
            return Outcome::refused(key!("reason-eplan-no-change"));
        };
        self.show_update_card(&plan)
    }

    /// Save of the set (Save n to My parts): its new and changed parts written into My parts, read again as My parts is
    /// now; a table's map saved for its source. The list then shows My parts.
    pub(super) fn save_set(&mut self) -> Outcome {
        let Some(shown) = self.import_set() else {
            return Outcome::refused(key!("reason-no-import-set"));
        };
        let Some(set) = shown.set.clone() else {
            // The columns do not read yet, which the mapping says under itself.
            let why = shown.map.as_ref().and_then(PartsMap::error_text);
            return why.map_or_else(
                || Outcome::refused(key!("reason-no-import-set")),
                |message| Outcome::Failed { message },
            );
        };
        let map = shown.map.clone();
        let (Some(session), _) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let (new, changed) = match session.save_set(&set) {
            Ok(c) => c,
            // My parts changed since the table was read: nothing is written, the rows are judged anew and shown.
            Err(ew_api::parts_set::SetSaveError::Changed(fresh)) => {
                if let Some(shown) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) {
                    shown.set = Some(*fresh);
                }
                self.parts_refresh();
                self.set_row_shown();
                return Outcome::refused(key!("reason-set-read-again"));
            }
            Err(ew_api::parts_set::SetSaveError::Catalog(catalog::CatalogError::Library(
                ew_api::library::LibraryError::NotFound,
            ))) => {
                return failed(key!("error-part-no-my-parts"), &[]);
            }
            Err(ew_api::parts_set::SetSaveError::Catalog(e)) => {
                return failed(key!("error-parts-import"), &[&catalog_error_words(&e)]);
            }
        };
        // The map is saved with the set it read, not before. The parts are in My parts by now, so a map that cannot
        // be kept is said beside them, and the list shows them saved all the same.
        let map_kept = match (&map, self.config.config_dir.as_deref()) {
            (Some(map), Some(dir)) => match map.column_map() {
                Ok(columns) => catalog::save_column_map(dir, &map.source, &columns)
                    .map(|_| ())
                    .map_err(|e| catalog_error_words(&e)),
                Err(_) => Ok(()),
            },
            _ => Ok(()),
        };
        self.libraries_changed();
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.set = None;
            place.scope = ew_api::parts::PartScope::Mine;
        }
        self.parts_refresh();
        let saved = match &map_kept {
            Ok(()) => strings::format(
                key!("toast-parts-set-saved"),
                &[&set.file, &new.to_string(), &changed.to_string()],
            ),
            Err(why) => strings::format(
                key!("toast-parts-set-saved-map-not"),
                &[&set.file, &new.to_string(), &changed.to_string(), why],
            ),
        };
        self.notify(saved, false);
        Outcome::Done
    }

    /// Discard of the set: it goes, nothing of it saved; the list shows All again.
    pub(super) fn discard_set(&mut self) -> Outcome {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.set = None;
            if place.scope == ew_api::parts::PartScope::Import {
                place.scope = ew_api::parts::PartScope::All;
            }
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// Fills the members from the map saved for the source key (`saved`), else from the headers that name a field. The
    /// words of what the saved map leaves out (a field no column fills, saved before such a field was refused), for a
    /// toast.
    fn prefill(&self, map: &mut PartsMap) -> Option<String> {
        if matches!(map.kind, MapKind::Report(_)) {
            self.prefill_report(map);
            return None;
        }
        let (saved, left_out) = self
            .config
            .config_dir
            .as_deref()
            .and_then(|dir| catalog::load_column_map(dir, &map.source).ok())
            .unzip();
        map.saved = saved.is_some();
        for c in &mut map.columns {
            c.member = match &saved {
                Some(m) => m
                    .columns()
                    .find(|(_, h)| *h == c.header)
                    .map(|(member, _)| member.name()),
                None => PartsMap::named_by(&c.header),
            };
        }
        // A member chosen twice by the headers is kept for the first column only.
        let mut chosen = std::collections::BTreeSet::new();
        for c in &mut map.columns {
            if let Some(m) = &c.member
                && !chosen.insert(m.clone())
                && !map.saved
            {
                c.member = None;
            }
        }
        map.error = map.column_map().err();
        let left_out: Vec<String> = left_out
            .unwrap_or_default()
            .iter()
            .map(|e| ew_api::import::said(&e.say(), strings::rule_language()))
            .collect();
        (!left_out.is_empty()).then(|| {
            strings::format(
                key!("toast-parts-map-left-out"),
                &[&map.source, &ew_l10n::listed(&left_out)],
            )
        })
    }

    /// Whether the table `input` of `path` reads as a parts table without asking: a map is saved for its source key,
    /// or its headers name the maker and the part number (File ▸ Import… then goes on to Parts).
    pub(in crate::shell) fn reads_as_parts_table(
        &self,
        path: &std::path::Path,
        input: &catalog::ImportInput,
    ) -> bool {
        let Ok(columns) = catalog::table_columns(
            input,
            None,
            catalog::TableKind::List,
            &[],
            &catalog::table_limits(),
        ) else {
            return false;
        };
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let saved = self
            .config
            .config_dir
            .as_deref()
            .is_some_and(|dir| catalog::load_column_map(dir, &catalog::source_key_for(&file)).is_ok());
        let named: Vec<String> = columns
            .iter()
            .filter_map(|c| PartsMap::named_by(&c.header))
            .collect();
        saved
            || ["manufacturer", "part_number"]
                .iter()
                .all(|m| named.iter().any(|n| n == m))
    }

    /// Fills a report's members from the mapping saved for the source key (and takes its kind).
    fn prefill_report(&self, map: &mut PartsMap) {
        let saved = self
            .config
            .config_dir
            .as_deref()
            .and_then(|dir| eplan::load_report_map(dir, &map.source));
        map.saved = saved.is_some();
        if let Some(m) = &saved {
            map.kind = MapKind::Report(m.target);
        }
        for c in &mut map.columns {
            c.member = saved.as_ref().and_then(|m| {
                m.columns
                    .iter()
                    .find(|(_, h)| h.trim() == c.header)
                    .map(|(member, _)| member.clone())
            });
        }
        map.error = map.report_map().err();
    }

    /// The mapping step of the report spreadsheet `path` (read as `input`): its columns as detected, the members of
    /// the mapping saved for the file's source key (else none), a terminal diagram unless that mapping says another
    /// (FR-IMP-029).
    pub(in crate::shell) fn open_report_map(
        &mut self,
        path: PathBuf,
        input: &catalog::ImportInput,
    ) -> Outcome {
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let source = catalog::source_key_for(&file);
        // The header row of a report whose mapping is saved is the one that holds the mapping's headers.
        let saved = (self.config.config_dir.as_deref()).and_then(|dir| eplan::load_report_map(dir, &source));
        let names: Vec<&str> = (saved.iter())
            .flat_map(|m| m.columns.values().map(String::as_str))
            .collect();
        let columns = match catalog::table_columns(
            input,
            None,
            catalog::TableKind::Report,
            &names,
            &catalog::table_limits(),
        ) {
            Ok(c) => c,
            Err(e) => {
                return self
                    .import_failed(&file, &ew_api::import::refusal_said(&e, strings::rule_language()));
            }
        };
        let mut map = PartsMap {
            kind: MapKind::Report(ReportTarget::Terminals),
            source,
            file,
            path,
            saved: false,
            columns: columns
                .into_iter()
                .map(|c| MapColumn {
                    header: c.header,
                    sample: c.sample,
                    member: None,
                })
                .collect(),
            error: None,
        };
        self.prefill_report(&mut map);
        self.dialog = None;
        self.parts_map = Some(map);
        Outcome::Done
    }

    /// Import on a report's mapping: the mapping is saved under the source key (the next file of the report scheme
    /// finds it), then the report becomes a new project in `dir` (asked for when absent).
    fn report_map_import(&mut self, map: PartsMap, p: &Map<String, Value>) -> Outcome {
        let report = match map.report_map() {
            Ok(m) => m,
            Err(message) => {
                return Outcome::Failed {
                    message: crate::shell::tools::rejected_words(&message),
                };
            }
        };
        if let Some(dir) = self.config.config_dir.as_deref()
            && let Err(e) = eplan::save_report_map(dir, &map.source, &report)
        {
            return self.map_failed(catalog_error_text(&e));
        }
        let input = match catalog::read_input(&map.path, &catalog::table_limits()) {
            Ok(i) => i,
            Err(e) => return self.map_failed(catalog_error_text(&e)),
        };
        let outcome = self.run_report_import(p, &map.file, &input, report, &map.source);
        if outcome == Outcome::Done && self.dialog.is_none() && self.prompt.is_none() {
            self.parts_map = None;
        }
        outcome
    }

    /// `parts.map {source?, column?, member?, target?}`: sets the source key (a map saved for it fills the members)
    /// and the member the column with header `column` imports as (`member` empty or absent: not imported). On the set
    /// of a table in Parts the set is read again at once; else the EPLAN report's mapping card (`target` its kind).
    pub(crate) fn act_parts_map(&mut self, p: &Map<String, Value>) -> Outcome {
        let (source, column, member, target) = match (
            string_param(p, "source"),
            string_param(p, "column"),
            string_param(p, "member"),
            string_param(p, "target"),
        ) {
            (Ok(s), Ok(c), Ok(m), Ok(t)) => (
                s.map(str::to_owned),
                c.map(str::to_owned),
                m.map(str::to_owned),
                t.map(str::to_owned),
            ),
            (Err(e), _, _, _) | (_, Err(e), _, _) | (_, _, Err(e), _) | (_, _, _, Err(e)) => return e,
        };
        let in_place = self.import_set().is_some_and(|s| s.map.is_some());
        let taken = if in_place {
            self.parts_place
                .as_deref_mut()
                .and_then(|p| p.set.as_deref_mut())
                .and_then(|s| s.map.take())
        } else {
            self.parts_map.take()
        };
        let Some(mut map) = taken else {
            return Outcome::refused(key!("reason-no-parts-map"));
        };
        let mut left_out = None;
        let outcome = (|| {
            // A report's kind: the members of the other kinds are dropped.
            if let Some(t) = target {
                let MapKind::Report(_) = map.kind else {
                    return failed(key!("error-bad-param"), &["target"]);
                };
                let kind = match t.as_str() {
                    "devices" => ReportTarget::Devices,
                    "terminals" => ReportTarget::Terminals,
                    "connections" => ReportTarget::Connections,
                    _ => return failed(key!("error-bad-param"), &["target"]),
                };
                map.kind = MapKind::Report(kind);
                for c in &mut map.columns {
                    if c.member
                        .as_deref()
                        .is_some_and(|m| !kind.members().iter().any(|(k, _)| k == &m))
                    {
                        c.member = None;
                    }
                }
            }
            if let Some(source) = source {
                let source = source.trim().to_owned();
                if let Err(say) = catalog::check_source_key(&source) {
                    return Outcome::Failed {
                        message: ew_api::import::said(&say, strings::rule_language()),
                    };
                }
                if source != map.source {
                    map.source = source;
                    let had = map.columns.iter().map(|c| c.member.clone()).collect::<Vec<_>>();
                    left_out = self.prefill(&mut map);
                    // A key without a saved map keeps the members chosen so far.
                    if !map.saved {
                        for (c, m) in map.columns.iter_mut().zip(had) {
                            c.member = m;
                        }
                    }
                }
            }
            if let Some(header) = column {
                let Some(i) = map.columns.iter().position(|c| c.header == header) else {
                    return failed(key!("error-bad-param"), &["column"]);
                };
                let member = member.map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
                if let Some(m) = &member
                    && !map.member_choices(&header).contains(m)
                {
                    return failed(key!("error-bad-param"), &["member"]);
                }
                map.columns[i].member = member;
            }
            Outcome::Done
        })();
        map.error = match map.kind {
            MapKind::Parts => map.column_map().err(),
            MapKind::Report(_) => map.report_map().err(),
        };
        if in_place {
            let input = self.import_set().and_then(|s| s.input.clone());
            match input {
                Some(input) => self.read_set(input, map),
                None => {
                    if let Some(s) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) {
                        s.map = Some(map);
                    }
                }
            }
        } else {
            self.parts_map = Some(map);
        }
        if let Some(note) = left_out {
            self.notify(note, false);
        }
        outcome
    }

    /// `parts.map_import`: Import on the EPLAN report's mapping card (the report becomes a new project, `dir` asked for
    /// when absent); refused while the map is not usable (its message under the table).
    pub(crate) fn act_parts_map_import(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(map) = self.parts_map.clone() else {
            return Outcome::refused(key!("reason-no-parts-map"));
        };
        self.report_map_import(map, p)
    }

    /// A failed import of the mapping step: the message under the table, the card stays open.
    fn map_failed(&mut self, message: ew_api::Text) -> Outcome {
        let words = crate::shell::tools::rejected_words(&message);
        if let Some(m) = self.parts_map.as_mut() {
            m.error = Some(message);
        }
        Outcome::Failed { message: words }
    }
}

/// What an import of EPLAN parts files was asked for.
enum Chosen {
    /// One file.
    One(PathBuf),
    /// Of several chosen at once, the EPLAN parts files and the names of those of another kind.
    Several(Vec<PathBuf>, Vec<String>),
}

/// EPLAN parts files' read, for its end (`eplan_set_read` of parts' lens): the read against My parts, the files read
/// for the open project's copies, and the function definitions they were read with.
struct EplanRead {
    read: Read,
    held: Option<catalog::PartsImport>,
    fndefs: eplan::FndefMap,
}

/// What was read against My parts, with what the set reads it again from.
enum Read {
    One(catalog::ImportInput, catalog::PartsImport),
    Several(Vec<PathBuf>, Vec<String>, eplan::FilesRead),
}

/// The name of the file at `path`, empty where it names none.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl Area<State> {
    /// The card of part copy `part` (held or of an installed library, F22); `None` without a project or such a part.
    pub fn part_card(&self, part: ew_api::output::Uuid) -> Option<crate::part_card::PartCardView> {
        let card = self.project.as_ref()?.session.part_card(part)?;
        Some(crate::part_card::PartCardView::of(card))
    }

    /// The card of the first part of device `device`; `None` for a device without a part.
    pub fn device_part_card(&self, device: ew_api::output::Uuid) -> Option<crate::part_card::PartCardView> {
        self.part_card(self.device_part(device)?)
    }

    /// The part copy of device `device`'s own part; `None` without a project or a part of its own.
    pub(crate) fn device_part(&self, device: ew_api::output::Uuid) -> Option<ew_api::output::Uuid> {
        self.project.as_ref()?.session.device_part(device)
    }
}
