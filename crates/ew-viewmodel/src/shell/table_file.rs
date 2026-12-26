// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A navigator table's export to a file and the round trip's import from one,
//! in the table mode of the focused navigator, or of the one navigator shown in it.
//!
//! **The table**: `Session::table_export` of the view's key, cut to the rows on show (matched by row ID, in
//! the order on show) and the columns on show (matched by column key, in their order); the writer keeps the hidden `id`
//! column and the `_ew` sheets, so the file re-imports. The key is `nav:<word>`, or `nav:strips/<strip>` while every
//! row on show sits under one strip of the Terminal strips navigator, as `ew export table strips --strip` names it.
//!
//! **The export** is a job ([`crate::jobs::JobKind::Table`]) under the PDF export's file rule and refusals; the
//! **import** reads the file (the reader's `Limits`) and opens [`CardOrigin::TableImport`] in the Preview tab, whose
//! Apply commits the kept preview of the import's one `fields.set_many` (`Whole::commit`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use ew_api::commands::{Command as _, SetManyFields};
use ew_api::output::{
    CsvOptions, ImportTableOptions, NavKind, NavRole, Preset, Table, TableImportError, TableRow,
    with_base_digest,
};
use ew_api::{AnyCommand, Submit};
use serde_json::{Map, Value};

use super::jobs::{absolute_target, bool_param, inside};
use super::navigation::bump;
use super::said::Banner;
use super::tools::Kept;
use super::{Mode, Outcome, Prompt, failed, string_param};
use crate::jobs::TableFile;
use crate::key;
use crate::layout::PaneKind;
use crate::properties::{Card, PendingEdit, TableImportCard};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use crate::tools::{PreviewRefusal, PreviewState};

/// Whether `path` names a CSV file (its extension, any case).
fn is_csv(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

/// Why the table a file holds is not one of this project's, by its typed cause (no key, no option name).
fn table_error(e: &ew_api::output::TableError) -> String {
    use ew_api::output::TableError as T;
    match e {
        T::UnknownNavigator(word) => strings::format(key!("error-table-import-navigator"), &[word]),
        T::StripElsewhere => strings::text(key!("error-table-import-strip-elsewhere")).to_owned(),
        T::UnknownStrip(tag, _) => strings::format(key!("error-table-import-no-strip"), &[tag]),
        T::AmbiguousStrip(tag, _) => strings::format(key!("error-table-import-strip-twice"), &[tag]),
        T::UnknownTable(_) => strings::text(key!("error-table-import-table")).to_owned(),
        T::Sql => strings::text(key!("error-table-import-sql")).to_owned(),
        // The report layer's own sentence is English: the reason stays with the command line.
        T::Rows(_) => strings::text(key!("error-table-import-rows")).to_owned(),
    }
}

/// A whole-file refusal of an import in words (no ID, no option name).
fn import_error(e: &TableImportError) -> String {
    match e {
        TableImportError::Read(why) => strings::format(
            key!("error-table-import-read"),
            &[&ew_api::import::refusal_said(why, strings::rule_language())],
        ),
        TableImportError::Format(found) => strings::format(key!("error-table-import-format"), &[found]),
        TableImportError::OtherProject(_) => strings::text(key!("error-table-import-project")).to_owned(),
        TableImportError::CsvNoTable => strings::text(key!("error-table-import-csv-no-table")).to_owned(),
        TableImportError::NoTable => strings::text(key!("error-table-import-no-table")).to_owned(),
        TableImportError::Table(e) => table_error(e),
        TableImportError::NoIdColumn => strings::text(key!("error-table-import-id")).to_owned(),
        TableImportError::TooManyCells(n) => {
            strings::format(key!("error-table-import-many"), &[&n.to_string()])
        }
        // The stop of an importer, in its one set of words.
        TableImportError::Panicked(_) => ew_api::import::Said::said(e, strings::rule_language()),
    }
}

impl Frame {
    /// The navigator Export table… and Import table… read, for their predicate and their actions alike:
    /// the focused one when it is in table mode (the Messages pane, focused, too: its action refuses as
    /// `navigator.table` does), else the one navigator shown in table mode (in front in its pane, not behind another
    /// tab); with several shown and none of them focused, the reason says to click one.
    pub(crate) fn table_file_nav(&self) -> Result<NavKind, Key<'static>> {
        let in_table = |k: NavKind| self.generic(k).is_some_and(|n| n.table_mode().is_some());
        let in_front = |k: NavKind| {
            let pane = match k {
                NavKind::Pages => PaneKind::Pages,
                k => PaneKind::Navigator(k),
            };
            self.layout().shown_in_place_of(pane) == Some(pane)
        };
        Ok(match self.focused_navigator() {
            Some(k) if k == NavKind::Messages || in_table(k) => k,
            _ => {
                let pages = self.pages_table.is_some().then_some(NavKind::Pages);
                let shown: Vec<NavKind> = pages
                    .into_iter()
                    .chain(self.open_navigators())
                    .filter(|k| in_table(*k) && in_front(*k))
                    .collect();
                match shown.as_slice() {
                    [k] => *k,
                    [] => return Err(key!("reason-table-off")),
                    _ => return Err(key!("reason-table-which")),
                }
            }
        })
    }

    /// The navigator whose table the two actions read ([`Frame::table_file_nav`]); the Messages pane refuses as
    /// `navigator.table` does.
    fn file_table_kind(&self) -> Result<NavKind, Outcome> {
        let kind = self.table_file_nav().map_err(|reason_key| Outcome::Refused {
            reason: reason_key.into(),
        })?;
        if kind == NavKind::Messages {
            return Err(failed(key!("error-nav-no-table"), &[kind.word()]));
        }
        Ok(kind)
    }

    /// The table key of navigator `kind`'s view, the node keys of its rows on show and its column keys on show.
    fn shown_table(&self, kind: NavKind) -> Option<(String, Vec<String>, Vec<String>)> {
        let n = self.generic(kind)?;
        let mode = n.table_mode()?;
        let table = n.table()?;
        let rows: Vec<u32> = n.visible().iter().map(|r| r.node).collect();
        let parent = |i: &u32| table.nodes[*i as usize].parent;
        let strip = match rows.first().map(parent) {
            Some(Some(p)) if kind == NavKind::Strips && rows.iter().all(|i| parent(i) == Some(p)) => {
                let node = &table.nodes[p as usize];
                (node.role == NavRole::Strip)
                    .then(|| node.records.first())
                    .flatten()
            }
            _ => None,
        };
        let key = match strip {
            Some(id) => format!("nav:strips/{id}"),
            // The navigator's own table, whose rows these are (the fluid navigator's tube rows are not the tube
            // table's).
            None => format!("nav:{}", kind.word()),
        };
        let row_keys = rows
            .iter()
            .map(|i| table.nodes[*i as usize].key.clone())
            .collect();
        let columns = mode
            .shown_columns(table)
            .into_iter()
            .map(|c| table.columns[c].key.clone())
            .collect();
        Some((key, row_keys, columns))
    }

    /// The table of navigator `kind`'s view, cut to its rows and columns on show, as a CSV in `preset` holds it
    /// (`None`: a workbook's).
    fn restricted_table(&self, kind: NavKind, preset: Option<Preset>) -> Result<Table, Outcome> {
        let (Some((key, rows, columns)), Some(project)) = (self.shown_table(kind), &self.project) else {
            return Err(Outcome::refused(key!("reason-table-off")));
        };
        let full = match preset {
            Some(preset) => project.session.table_export_csv(&key, preset),
            None => project.session.table_export(&key),
        }
        .map_err(|_| failed(key!("error-nav-no-export"), &[kind.word()]))?;
        let picked: Vec<usize> = columns
            .iter()
            .filter_map(|k| full.columns.iter().position(|c| c.key == *k))
            .collect();
        let by_id: BTreeMap<&str, &TableRow> = full
            .rows
            .iter()
            .filter_map(|r| Some((r.id.as_deref()?, r)))
            .collect();
        let rows = rows
            .iter()
            .filter_map(|k| by_id.get(k.as_str()))
            .map(|r| TableRow {
                id: r.id.clone(),
                heading: r.heading,
                cells: picked.iter().filter_map(|c| r.cells.get(*c).cloned()).collect(),
            })
            .collect();
        Ok(Table {
            name: full.name.clone(),
            key: full.key.clone(),
            columns: picked.iter().map(|c| full.columns[*c].clone()).collect(),
            rows,
        })
    }

    /// `navigator.export_table {path?, format?, preset?, replace?, wait?}`: the focused navigator's table on show as a
    /// job writing `path` (XLSX, or CSV with `format: csv` or a `.csv` name) through its hidden sibling. A CSV takes
    /// the spreadsheet preset of the project's decimal mark ([`Preset::spreadsheet`]) unless `preset` names another;
    /// `ew` writes no `id` column and is refused.
    pub(crate) fn act_export_table(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.file_table_kind());
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => absolute_target(PathBuf::from(path)),
            // The native save dialog asks about an existing file itself, so its answer carries `replace`.
            Ok(None) => {
                let mut rest = p.clone();
                rest.insert("replace".to_owned(), Value::Bool(true));
                return self.need_path("navigator.export_table", Prompt::SaveTable, "path", &rest);
            }
        };
        let (replace, wait) = match (bool_param(p, "replace", false), bool_param(p, "wait", true)) {
            (Ok(r), Ok(w)) => (r, w),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let csv = match string_param(p, "format") {
            Err(e) => return e,
            Ok(Some(f)) => f == "csv",
            Ok(None) => is_csv(&path),
        };
        let preset = match string_param(p, "preset") {
            Err(e) => return e,
            Ok(None) => None,
            Ok(Some(_)) if !csv => return failed(key!("error-table-preset-csv"), &[]),
            Ok(Some(name)) => match Preset::parse(name) {
                Some(Preset::Ew) => {
                    return Outcome::refused(key!("reason-table-preset-ew"));
                }
                Some(preset) => Some(preset),
                None => return failed(key!("error-table-preset"), &[name]),
            },
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return failed(key!("error-bad-param"), &["path"]);
        };
        if self.jobs.running() > 0 {
            return Outcome::refused(key!("reason-export-running"));
        }
        if inside(&project.dir, &path) {
            return Outcome::refused(key!("reason-export-into-project"));
        }
        if path.exists() && !replace {
            return Outcome::refused(key!("reason-file-exists"));
        }
        let preset =
            csv.then(|| preset.unwrap_or_else(|| Preset::spreadsheet(project.session.decimal_comma())));
        let table = or_return!(self.restricted_table(kind, preset));
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let rev = project.session.world().rev.0;
        let epoch = project.epoch;
        let file = if let Some(preset) = preset {
            TableFile::Csv {
                table,
                options: CsvOptions::preset(preset),
            }
        } else {
            // No creation date, as `ew export table` without `SOURCE_DATE_EPOCH`; `_ew`'s `rev` is this revision.
            let meta = with_base_digest(&project.session.workbook_meta(None), std::slice::from_ref(&table));
            TableFile::Xlsx { table, meta }
        };
        let number = match self.jobs.start_table(file, path, name, rev, epoch) {
            Ok(n) => n,
            Err(_) => {
                return self.fail_banner(Banner::of(
                    key!("error-export"),
                    &[strings::text(key!("error-no-thread"))],
                ));
            }
        };
        // Headless the step waits for its job unless `wait: false`; the window never waits.
        if self.mode == Mode::Headless && wait {
            return self.wait_job(number);
        }
        Outcome::Done
    }

    /// `navigator.import_table {path?}`: reads the file against the focused navigator's table (a CSV against the
    /// view's key) and opens the import's card in the Preview tab; nothing is committed until its Apply.
    pub(crate) fn act_import_table(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.file_table_kind());
        // A table without one editable column has nothing a file could change.
        if ew_api::output::navigator_columns(kind)
            .iter()
            .all(|c| c.route.is_none())
        {
            return Outcome::refused(key!("reason-table-nothing-to-import"));
        }
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => PathBuf::from(path),
            Ok(None) => return self.need_path("navigator.import_table", Prompt::OpenTable, "path", p),
        };
        let Some((key, _, _)) = self.shown_table(kind) else {
            return Outcome::refused(key!("reason-table-off"));
        };
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let input = match ew_api::catalog::read_input(&path, &ew_api::catalog::table_limits()) {
            Ok(i) => i,
            Err(ew_api::catalog::CatalogError::Io(name, e)) if e.kind() == std::io::ErrorKind::NotFound => {
                return failed(key!("error-table-import-missing"), &[&name]);
            }
            Err(ew_api::catalog::CatalogError::Io(name, e)) => {
                return failed(
                    key!("error-table-import-open"),
                    &[&name, &crate::jobs::io_cause(&e)],
                );
            }
            Err(e) => {
                return failed(
                    key!("error-table-import-read"),
                    &[&super::refusals::catalog_error_words(&e)],
                );
            }
        };
        let take_file = or_return!(bool_param(p, "take_file", false));
        let bytes = std::sync::Arc::new(input.bytes().to_vec());
        self.open_table_import(input.name().to_owned(), bytes, key, take_file, rev)
    }

    /// `preview.take_file {on?}`: the table import card's switch "Take the file's values"
    /// reads the bytes the card keeps again with `take_file` on (or off; without `on` it flips), so a cell changed in
    /// both takes the file's value; the card shows the new reading.
    pub(crate) fn act_preview_take_file(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(CardOrigin::TableImport(c)) = self.property_grid.card.as_ref().map(|c| &c.origin) else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let on = or_return!(bool_param(p, "on", !c.take_file));
        let (source, bytes, table) = (
            c.source.clone(),
            std::sync::Arc::clone(&c.bytes),
            c.import.table.clone(),
        );
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        self.open_table_import(source, bytes, table, on, rev)
    }

    /// Reads `bytes` (the file `source`) against table `key` with `take_file` and opens its card in the Preview tab.
    fn open_table_import(
        &mut self,
        source: String,
        bytes: std::sync::Arc<Vec<u8>>,
        key: String,
        take_file: bool,
        rev: u64,
    ) -> Outcome {
        let submit = Submit::from(self.origin());
        #[cfg(debug_assertions)]
        let fault = self.jobs.hooks.panic_at == Some("table-read");
        let calls = &self.calls;
        let Some(project) = &mut self.project else {
            return Outcome::Done;
        };
        let options = ImportTableOptions {
            table: Some(key),
            take_file,
            ..ImportTableOptions::default()
        };
        let import = match ew_api::output::guard_table_read(&source, || {
            #[cfg(debug_assertions)]
            if fault {
                panic!("a test fault in the table read");
            }
            project.session.table_import(&bytes, &options)
        }) {
            Ok(i) => i,
            Err(e) => {
                return Outcome::Failed {
                    message: import_error(&e),
                };
            }
        };
        // The Preview tab's lists come from the command's preview; an import without one previews nothing.
        let (params, result, derived) = match &import.command {
            Some(cmd) => {
                bump(calls, |c| c.preview_with += 1);
                let result = project.session.preview_with(cmd, submit);
                let derived = match &result {
                    Ok(p) => project.session.derived_diff(p),
                    Err(_) => Default::default(),
                };
                let result = result.map_err(PreviewRefusal::command);
                (cmd.params.clone(), result, derived)
            }
            None => (
                Value::Null,
                Err(PreviewRefusal::shell(strings::keyed(
                    key!("table-nothing"),
                    Vec::new(),
                ))),
                Default::default(),
            ),
        };
        let changes = import.counts().changed;
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: params.clone(),
                name: SetManyFields::NAME.to_owned(),
                result,
                derived,
            },
            edit: PendingEdit {
                label: ew_api::Text::bare(source.as_str()),
                // The round trip commits one `fields.set_many` (the file's cells, as the table's gestures make it).
                ..PendingEdit::for_command(AnyCommand::named::<SetManyFields>(params))
            },
            targets: changes,
            changes,
            reason: key!("reason-table-import"),
            origin: CardOrigin::TableImport(Box::new(TableImportCard {
                source,
                import,
                bytes,
                take_file,
            })),
            page_delete: None,
        });
        Outcome::Done
    }
}

impl Whole {
    /// Apply on a table import card: the import's one `fields.set_many`, one undo step, committed from the kept
    /// preview the card showed, as every card commits; with nothing to apply it is refused and the card stays; a
    /// project changed since the read is refused in words and the card stays (the cells' values before are those of
    /// the read, so the file is read again rather than the command previewed again).
    pub(super) fn apply_table_import_card(&mut self, card: Card) -> Outcome {
        let CardOrigin::TableImport(c) = &card.origin else {
            return Outcome::Done;
        };
        // A file that changes nothing has no Apply; the card stays.
        if c.nothing_to_import() {
            self.property_grid.card = Some(card);
            return Outcome::refused(key!("reason-table-import-nothing"));
        }
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        if card.preview.base_rev != rev {
            self.property_grid.card = Some(card);
            return Outcome::refused(key!("reason-table-import-stale"));
        }
        if let Some(message) = card.preview.refusal_words() {
            self.property_grid.card = Some(card);
            return Outcome::Failed { message };
        }
        let (changed, source) = (c.import.counts().changed, c.source.clone());
        let Card { preview, edit, .. } = card;
        let out = self.commit(&edit.command, Kept::Card(preview, None));
        if out == Outcome::Done {
            let toast =
                strings::format_counted(crate::count_key!("toast-table-imported"), changed, &[&source]);
            self.notify(toast, true);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A read that panicked, under the guard the window calls it through, is the banner's S2
    /// whole, with the file's name.
    #[test]
    fn a_panicked_read_is_worded_with_the_file() {
        let e = ew_api::output::guard_table_read("parts.csv", || -> Result<(), TableImportError> {
            panic!("a hostile file")
        })
        .unwrap_err();
        assert_eq!(
            import_error(&e),
            "The importer stopped on an internal error while reading parts.csv. Nothing was imported."
        );
    }

    /// A whole-file refusal says the reason it holds, in both languages: the format found, the strip named (each read
    /// "not a table of this project" or "not a table that ElektraWatt exported").
    #[test]
    fn a_refused_file_says_its_reason_in_both_languages() {
        use ew_api::output::TableError;
        let format = TableImportError::Format("ew-table 9".into());
        let strip = TableImportError::Table(TableError::UnknownStrip("-X9".into(), Vec::new()));
        let words = |locale| {
            strings::set_locale(locale);
            [import_error(&format), import_error(&strip)]
        };
        let (english, dutch) = (words("en"), words("nl"));
        strings::set_locale("en");
        assert_eq!(
            english,
            [
                "The table in the workbook has the format “ew-table 9”, which this version cannot read. Export the table again.",
                "The file contains the table of the terminal strip “-X9”, which this project does not have."
            ]
        );
        assert_eq!(
            dutch,
            [
                "De tabel in de werkmap heeft het formaat “ew-table 9”, dat deze versie niet kan lezen. Exporteer de tabel opnieuw.",
                "Het bestand bevat de tabel van klemmenstrook “-X9”, die dit project niet heeft."
            ]
        );
    }
}
