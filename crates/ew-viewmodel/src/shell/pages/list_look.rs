// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! List columns… and Custom rows… (`report_block.columns`, `report_block.rows`, doc 09 §3.8): what the list on
//! show prints, each in one form, written to its report block in one undo step (`fields.set_many`).
//!
//! - **List columns…**: the caption and the legend, and a table of every column of the list's report kind, one row each
//!   (its heading in the window's language): a tick to print it, a heading of its own (empty: the kind's), its width (a
//!   share of the table's width) and its order (a number; empty after the numbered ones, in the table's order). With a
//!   legend selected on its panel page, the same table for the legend (its description one of its columns), without
//!   the caption and the legend line, which a legend does not print.
//! - **Custom rows…**: a table of the printed columns, one row per row the list holds that the model does not, and
//!   three empty rows to fill; a row left empty is left out. A cell of a column the list does not print stays as it is.
//!
//! The forms' table carries its cells under the window's words for its columns, so a script sets the same members with
//! `fields.set` on the block (paths `columns`, `caption`, `legend`, `added_rows`). Neither form shows on a page that is
//! not a list's, and a table of contents takes no rows of its own.
//!
//! **Export list…** (`lists.export`, doc 13-workshop-lists) writes the list on show as a file, Excel or CSV by its name,
//! by the one writer of the package's lists (`ew_api::output::list_output`): the columns its page prints, the Excel
//! file in the project's language, the CSV in English.

use std::path::PathBuf;

use ew_api::output::{
    CsvOptions, Id, ListFormat, ListLook, Preset, RowExport, RowsOutput, Uuid, list_output,
};
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::properties::LISTS_FRAME_ROW;
use crate::shell::forms::CABLE_FROM_WIRES;
use crate::shell::jobs::{absolute_target, bool_param, inside};
use crate::shell::supply_rows::is_supply_form;
use crate::shell::whole::Area;
use crate::shell::{
    Dialog, FormDialog, FormField, FormRow, FormTable, Outcome, Prompt, TICK, TICKED, failed, string_param,
};
use crate::strings::{self, Key};
use ew_api::commands::SetManyFields;
use ew_api::commands::{KindName, SetFields};

/// List columns…'s action.
const COLUMNS: &str = "report_block.columns";
/// Custom rows…'s action.
const ROWS: &str = "report_block.rows";
/// The empty rows Custom rows… offers under the rows the list holds.
const SPARE_ROWS: usize = 3;

/// The words of List columns…'s table columns, in its order: print, heading, width, order.
fn column_words() -> [String; 4] {
    [
        key!("list-columns-print"),
        key!("list-columns-heading"),
        key!("list-columns-width"),
        key!("list-columns-order"),
    ]
    .map(|k| strings::text(k).to_owned())
}

/// The headings of the columns `look` prints, in its order, each made unique by a number where two read alike (a wire
/// list's two "CP"), so that a form table can key its cells by them.
fn printed_headings(look: &ListLook) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for c in look.columns.iter().filter(|c| c.shown) {
        let base = if c.heading.is_empty() {
            c.label.clone()
        } else {
            c.heading.clone()
        };
        let mut name = base.clone();
        let mut n = 1;
        while out.iter().any(|(_, h)| *h == name) {
            n += 1;
            name = format!("{base} {n}");
        }
        out.push((c.key.clone(), name));
    }
    out
}

/// The cells of a row of a form table's parameter, by column word.
fn row_cells(row: Option<&Value>) -> Map<String, Value> {
    row.and_then(|r| r.get("values"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// A text field of a form.
fn text_field(name: &'static str, label_key: Key<'static>, value: String) -> FormField {
    FormField {
        label: None,
        name: name.into(),
        label_key,
        choices: &crate::shell::choices::NONE,
        options: Vec::new(),
        value,
    }
}

/// One edit of `fields.set_many` on the block `block`.
fn edit(block: Uuid, path: &str, value: Value) -> SetFields {
    SetFields {
        kind: KindName::ReportBlock,
        targets: vec![Id::from_uuid(block)],
        path: path.to_owned(),
        value,
        copies: Vec::new(),
    }
}

/// A text member's value: the text, or `null` (none) when it is empty.
fn text_or_null(text: &str) -> Value {
    if text.is_empty() {
        Value::Null
    } else {
        Value::String(text.to_owned())
    }
}

impl Area<State> {
    /// Whether the page on show is a page of a list (a generated page).
    pub(crate) fn shows_list(&self) -> bool {
        self.page_rows()
            .get(self.page_index())
            .is_some_and(|r| r.generated)
    }

    /// The legend selected alone on the panel page on show (an embedded report block there).
    pub(crate) fn selected_legend(&self) -> Option<ew_api::output::Uuid> {
        let panel = self.panel_tables()?;
        match self.tools.selection.items.as_slice() {
            [one] if panel.block(one.0).is_some() => Some(one.0),
            _ => None,
        }
    }

    /// The folio of the first page of the list `block` on show: the pages before the one on show that print the same
    /// list are its earlier pages.
    fn list_first_folio(&self, block: ew_api::output::Uuid) -> String {
        let rows = self.page_rows();
        let lang = strings::rule_language();
        let same = |i: usize| {
            rows.get(i).is_some_and(|r| {
                r.generated
                    && (self.project.as_ref())
                        .and_then(|p| p.session.list_look(r.id, lang))
                        .is_some_and(|l| l.block == block)
            })
        };
        let mut first = self.page_index();
        while first > 0 && same(first - 1) {
            first -= 1;
        }
        rows.get(first).map(|r| r.folio.clone()).unwrap_or_default()
    }

    /// The look of the list on show, its texts in the window's language: the list of a list page; else, with `legend`,
    /// the legend selected on its page; `None` otherwise.
    fn list_on_show(&self, legend: bool) -> Option<ListLook> {
        let session = &self.project.as_ref()?.session;
        let lang = strings::rule_language();
        if self.shows_list() {
            return session.list_look(self.focused_page_id()?, lang);
        }
        session.block_look(self.selected_legend().filter(|_| legend)?, lang)
    }

    /// The lines under the table of the open form `form` (doc 13 §3.7): of List columns…, what the column of row `row`
    /// (the row under the pointer) holds where its heading does not say it all, then where the choice is kept; of
    /// Incoming supply, what its rows say of where their potentials come in already (doc 08 §14.7, S15 and S25); of
    /// Cable…, the wires at an SH that is on no PE (doc 08 §7.2.1 rule 8); of another form the table's own line
    /// (`form-hint-<action>-<table>`, Fluid settings…' Estimated lengths), if any.
    pub fn form_table_note(&self, form: &FormDialog, row: Option<usize>) -> Vec<String> {
        if let Some(table) = form.table.as_ref().filter(|_| is_supply_form(form)) {
            return (table.supply.lines.iter())
                .filter_map(strings::Kept::words)
                .collect();
        }
        if form.action == CABLE_FROM_WIRES {
            return self.cable_shield_notes(form);
        }
        if form.action != COLUMNS {
            return (form.table.as_ref())
                .and_then(|t| form.note(t.name))
                .map(str::to_owned)
                .into_iter()
                .collect();
        }
        let Some(look) = self.list_on_show(true) else {
            return Vec::new();
        };
        row.and_then(|i| look.columns.get(i)?.note.as_ref())
            .map(strings::render)
            .into_iter()
            .chain([strings::text(key!("list-columns-kept")).to_owned()])
            .collect()
    }

    /// `edits` in one `fields.set_many`, then `toast`; a failure stays in the form of `action`.
    fn commit_look(&mut self, action: &str, edits: Vec<SetFields>, toast: String) -> Outcome {
        if !edits.is_empty() {
            let cmd = SetManyFields {
                edits,
                copies: Vec::new(),
            };
            match self.run_commit(&cmd) {
                Outcome::Done => self.notify(toast, true),
                Outcome::Failed { message } => return self.form_failed(action, message),
                other => return other,
            }
        }
        self.form_done(action, Outcome::Done)
    }

    /// `lists.export {path?, replace?}` (Output ▸ Workshop ▸ Export list…, and a list page's menu): the list on show as
    /// a file, a `.csv` name a CSV with English headings, any other an Excel file in the project's language, written whole or not
    /// at all. Without `path` the window asks for the file, whose dialog asks about a file that exists; a script's file
    /// that exists is replaced only with `replace`. Refused in words: no list on show, a file inside the project, a
    /// file that exists.
    /// The look of the list `block` when given (from Report blocks' context menu), else the list on show (`legend`
    /// allows a selected panel legend).
    fn list_look_for(&self, legend: bool, block: Option<&str>) -> Option<ListLook> {
        let session = &self.project.as_ref()?.session;
        let lang = strings::rule_language();
        if let Some(b) = block.and_then(|s| s.parse::<ew_api::output::Uuid>().ok()) {
            return session.block_look(b, lang);
        }
        self.list_on_show(legend)
    }

    pub(crate) fn act_list_export(&mut self, p: &Map<String, Value>) -> Outcome {
        let block_param = match string_param(p, "block") {
            Ok(b) => b.and_then(|s| s.parse::<ew_api::output::Uuid>().ok()),
            Err(e) => return e,
        };
        let Some(block) = block_param.or_else(|| self.list_on_show(false).map(|l| l.block)) else {
            return Outcome::refused(key!("reason-no-list-page"));
        };
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => absolute_target(PathBuf::from(path)),
            // The native save dialog asks about an existing file itself, so its answer carries `replace`.
            Ok(None) => {
                let mut rest = p.clone();
                rest.insert("replace".to_owned(), Value::Bool(true));
                // The list's own name, as the package names its file: two lists never land on one name.
                let name = self.project_session().and_then(|s| s.list_file_name(block));
                return match name {
                    Some(name) => self.need_path_named("lists.export", Prompt::SaveTable, &rest, name),
                    None => self.need_path("lists.export", Prompt::SaveTable, "path", &rest),
                };
            }
        };
        let replace = match bool_param(p, "replace", false) {
            Ok(r) => r,
            Err(e) => return e,
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return failed(key!("error-bad-param"), &["path"]);
        };
        if inside(&project.dir, &path) {
            return Outcome::refused(key!("reason-export-into-project"));
        }
        if path.exists() && !replace {
            return Outcome::refused(key!("reason-file-exists"));
        }
        let csv = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let format = if csv {
            let preset = Preset::spreadsheet(project.session.decimal_comma());
            ListFormat::Csv(CsvOptions::preset(preset))
        } else {
            ListFormat::Xlsx(project.session.workbook_meta(None).date)
        };
        let q = project.session.query();
        let block = block.to_string();
        let file = match list_output(&q, &RowExport::Report, Some(&block), &format) {
            Ok(f) => f,
            Err(e) => {
                return failed(
                    key!("error-export"),
                    &[&strings::render(&ew_api::output::rows_refusal(&e))],
                );
            }
        };
        let bytes = match file.output {
            RowsOutput::Csv(text) => text.into_bytes(),
            RowsOutput::Xlsx(bytes) => bytes,
        };
        let replaced = path.is_file();
        if let Err(e) = ew_api::file::write_replacing(&path, &bytes) {
            return failed(key!("error-export"), &[&crate::jobs::io_cause(&e)]);
        }
        let folder = path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        self.notify_written(
            crate::shell::jobs::said_replaced(
                strings::format(key!("toast-list-written"), &[&name]),
                1,
                replaced,
            ),
            "edit",
            (path, 1),
            folder,
        );
        Outcome::Done
    }

    /// `report_block.columns {caption?, legend?, columns?}` (Output ▸ List columns…): without a parameter the
    /// window opens the form of the list on show (see the module documentation); its Apply writes the caption, the
    /// legend and the printed columns in one step, a field left empty clearing its member; of a legend selected on its
    /// page, its printed columns only. Refused in words: no list on show and no legend selected, a width that is not a
    /// whole number of 1 or more, an order that is not a whole number, a row whose name is no column's (with the names
    /// of the columns), no column ticked.
    pub(crate) fn act_report_block_columns(&mut self, p: &Map<String, Value>) -> Outcome {
        let block_param = match string_param(p, "block") {
            Ok(b) => b.map(str::to_owned),
            Err(e) => return e,
        };
        let form_block = self
            .in_form_of(COLUMNS)
            .then_some(self.form_target)
            .flatten()
            .map(|u| u.to_string());
        let look_id = block_param.as_deref().or(form_block.as_deref());
        let Some(look) = self.list_look_for(true, look_id) else {
            return Outcome::refused(key!("reason-no-list-or-legend"));
        };
        // A legend prints neither a caption nor a legend line: its form offers its columns only.
        let legend = look_id.is_none() && !self.shows_list();
        let words = column_words();
        if !p.contains_key("columns")
            && !p.contains_key("caption")
            && !p.contains_key("legend")
            && !self.in_form_of(COLUMNS)
        {
            self.form_target = Some(look.block);
            // A printed column's order is its place among the printed ones.
            let mut printed = 0;
            let rows = look
                .columns
                .iter()
                .map(|c| FormRow {
                    key: c.label.clone(),
                    cells: vec![
                        if c.shown { TICKED } else { "" }.to_owned(),
                        c.heading.clone(),
                        c.width.to_string(),
                        if c.shown {
                            printed += 1;
                            printed.to_string()
                        } else {
                            String::new()
                        },
                    ],
                })
                .collect();
            return self.open_dialog(Dialog::Form(FormDialog {
                action: COLUMNS,
                title_key: key!("list-columns-title"),
                ok_key: key!("dialog-apply"),
                fields: if legend {
                    Vec::new()
                } else {
                    vec![
                        text_field("caption", key!("form-list-caption"), look.caption.clone()),
                        text_field("legend", key!("form-list-legend"), look.legend.clone()),
                    ]
                },
                error: None,
                table: Some(FormTable {
                    name: "columns",
                    heading_key: key!("list-columns-table"),
                    fixed: true,
                    key_label: key!("list-columns-column"),
                    add_key: key!("form-value-set-add"),
                    columns: vec![
                        (words[0].clone(), TICK.to_owned()),
                        (words[1].clone(), String::new()),
                        (words[2].clone(), String::new()),
                        (words[3].clone(), String::new()),
                    ],
                    rows,
                    lists: Vec::new(),
                    supply: Default::default(),
                }),
            }));
        }
        // In the form a field left empty clears its member; given as parameters, a member not named keeps its value.
        let in_form = self.in_form_of(COLUMNS);
        let text = |name: &str, now: &str| match p.get(name) {
            Some(Value::String(s)) if !legend => s.trim().to_owned(),
            None if !in_form => now.to_owned(),
            _ if legend => now.to_owned(),
            _ => String::new(),
        };
        let (caption, legend_line) = (text("caption", &look.caption), text("legend", &look.legend));
        let block = look.block;
        let mut edits = Vec::new();
        if caption != look.caption {
            edits.push(edit(block, "caption", text_or_null(&caption)));
        }
        if legend_line != look.legend {
            edits.push(edit(block, "legend", text_or_null(&legend_line)));
        }
        let toast_key = if legend {
            key!("toast-legend-columns")
        } else {
            key!("toast-list-columns")
        };
        // A list is named by its first page, whichever of its continuation pages is on show (915, not 915.3): the
        // change holds for the whole list. A legend by the page it stands on.
        let folio = if legend {
            self.current_folio().unwrap_or_default().to_owned()
        } else {
            self.list_first_folio(look.block)
        };
        let toast = strings::format(toast_key, &[&folio]);
        let Some(table) = p.get("columns").and_then(Value::as_array) else {
            return self.commit_look(COLUMNS, edits, toast);
        };
        // Each of the kind's columns by the row of its name: printed or not, its heading, width and order. A ticked
        // column without an order prints after the ticked row above it (the look lists a column it does not print after
        // the column before it in the kind's order).
        let mut chosen: Vec<(u32, usize, Value)> = Vec::new();
        let mut above = 0;
        fn name(row: &Value) -> &str {
            row.get("name").and_then(Value::as_str).unwrap_or_default()
        }
        let mut rows: Vec<&Value> = table.iter().collect();
        let mut row_of = |label: &str| {
            let n = rows.iter().position(|r| name(r) == label)?;
            Some(rows.remove(n))
        };
        let of_columns: Vec<_> = look.columns.iter().map(|c| (c, row_of(&c.label))).collect();
        if let Some(left) = rows.first() {
            let known: Vec<&str> = look.columns.iter().map(|c| c.label.as_str()).collect();
            let message = strings::format(key!("error-list-column"), &[name(left), &known.join(", ")]);
            return self.form_failed(COLUMNS, message);
        }
        for (i, (c, row)) in of_columns.into_iter().enumerate() {
            let cells = row_cells(row);
            let cell = |w: &str| {
                cells
                    .get(w)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned()
            };
            if cell(&words[0]) != TICKED {
                continue;
            }
            let width = cell(&words[2]);
            let weight = if width.is_empty() {
                c.width
            } else {
                match width.parse::<u32>() {
                    Ok(w) if w >= 1 => w,
                    _ => {
                        let message = strings::format(key!("error-list-width"), &[&c.label, &width]);
                        return self.form_failed(COLUMNS, message);
                    }
                }
            };
            let order = cell(&words[3]);
            let place = if order.is_empty() {
                above
            } else {
                match order.parse::<u32>() {
                    Ok(o) => o,
                    Err(_) => {
                        let message = strings::format(key!("error-list-order"), &[&c.label, &order]);
                        return self.form_failed(COLUMNS, message);
                    }
                }
            };
            above = place;
            let mut column = json!({"key": c.key, "weight": weight});
            let heading = cell(&words[1]);
            if !heading.is_empty() {
                column["heading"] = Value::String(heading);
            }
            chosen.push((place, i, column));
        }
        if chosen.is_empty() {
            return self.form_failed(COLUMNS, strings::text(key!("error-list-no-column")).to_owned());
        }
        chosen.sort_by_key(|(place, i, _)| (*place, *i));
        let columns: Vec<Value> = chosen.into_iter().map(|(_, _, c)| c).collect();
        // The columns as the list prints them now, to write only what changed.
        let now: Vec<Value> = look
            .columns
            .iter()
            .filter(|c| c.shown)
            .map(|c| {
                let mut column = json!({"key": c.key, "weight": c.width});
                if !c.heading.is_empty() {
                    column["heading"] = Value::String(c.heading.clone());
                }
                column
            })
            .collect();
        if columns != now {
            edits.push(edit(block, "columns", Value::Array(columns)));
        }
        self.commit_look(COLUMNS, edits, toast)
    }

    /// `report_block.rows {rows?}` (Output ▸ Custom rows…): without a parameter the window opens the form
    /// of the list on show (see the module documentation); its Apply writes the rows the list holds that the model does
    /// not, in one step, the empty ones left out. Refused in words: no list on show, a table of contents.
    pub(crate) fn act_report_block_rows(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(look) = self.list_on_show(false) else {
            return Outcome::refused(key!("reason-no-list-page"));
        };
        if look.contents {
            return Outcome::refused(key!("reason-list-contents"));
        }
        let headings = printed_headings(&look);
        if p.is_empty() && !self.in_form_of(ROWS) {
            let rows = look
                .added
                .iter()
                .map(|cells| {
                    headings
                        .iter()
                        .map(|(key, _)| {
                            cells
                                .iter()
                                .find(|(k, _)| k == key)
                                .map(|(_, v)| v.clone())
                                .unwrap_or_default()
                        })
                        .collect::<Vec<String>>()
                })
                .chain(std::iter::repeat_n(
                    vec![String::new(); headings.len()],
                    SPARE_ROWS,
                ))
                .enumerate()
                .map(|(i, cells)| FormRow {
                    key: (i + 1).to_string(),
                    cells,
                })
                .collect();
            return self.open_dialog(Dialog::Form(FormDialog {
                action: ROWS,
                title_key: key!("list-rows-title"),
                ok_key: key!("dialog-apply"),
                fields: Vec::new(),
                error: None,
                table: Some(FormTable {
                    name: "rows",
                    heading_key: key!("list-rows-table"),
                    fixed: true,
                    key_label: key!("list-rows-row"),
                    add_key: key!("form-value-set-add"),
                    columns: headings.iter().map(|(_, h)| (h.clone(), String::new())).collect(),
                    rows,
                    lists: Vec::new(),
                    supply: Default::default(),
                }),
            }));
        }
        let table = p
            .get("rows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut rows: Vec<Value> = Vec::new();
        for i in 0..table.len() {
            let cells = row_cells(table.get(i));
            // The cells of the columns the list does not print stay as the row holds them.
            let mut out: Map<String, Value> = look
                .added
                .get(i)
                .into_iter()
                .flatten()
                .filter(|(k, _)| !headings.iter().any(|(key, _)| key == k))
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            for (key, heading) in &headings {
                if let Some(text) = cells.get(heading).and_then(Value::as_str).map(str::trim)
                    && !text.is_empty()
                {
                    out.insert(key.clone(), Value::String(text.to_owned()));
                }
            }
            if !out.is_empty() {
                rows.push(json!({ "cells": out }));
            }
        }
        let n = rows.len();
        let value = if rows.is_empty() {
            Value::Null
        } else {
            Value::Array(rows)
        };
        let now: Vec<Value> = look
            .added
            .iter()
            .map(|cells| {
                let map: Map<String, Value> = cells
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect();
                json!({ "cells": map })
            })
            .collect();
        let same = match &value {
            Value::Array(rows) => *rows == now,
            _ => now.is_empty(),
        };
        let edits = if same {
            Vec::new()
        } else {
            vec![edit(look.block, "added_rows", value)]
        };
        let folio = self.current_folio().unwrap_or_default().to_owned();
        let toast = match n {
            0 => strings::format(key!("toast-list-rows-none"), &[&folio]),
            _ => strings::format_counted(crate::count_key!("toast-list-rows"), n, &[&folio]),
        };
        self.commit_look(ROWS, edits, toast)
    }
}

impl Area<State> {
    /// The lists that print on pages of their own (the page-oriented report blocks), each with its form.
    fn list_blocks(&self) -> Vec<(ew_api::output::Uuid, ew_api::output::Uuid)> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        q.report_blocks()
            .iter()
            .filter(|(_, b)| b.embedded.is_none())
            .map(|(id, b)| (id.as_uuid(), b.form.as_uuid()))
            .collect()
    }

    /// The project's sheet gets Frame of the lists, which the project's face puts under Drawing: the frame every list
    /// prints on (each list's report block keeps its own Form, doc 09 §3.8), its value the frame they share by name,
    /// or each named where they differ; a
    /// choice of the project's forms sets it on every list at once ([`Self::commit_lists_frame`]). A generated
    /// page's read-only Form row points here.
    pub(in crate::shell) fn lists_frame_in_row(
        &self,
        sheet: &mut crate::properties::PropertySheet,
        forms: &[(ew_api::output::Uuid, String)],
    ) {
        use crate::properties::{Category, EditRoute, FieldType, PropRow, RowAction, RowValue};
        let blocks = self.list_blocks();
        if blocks.is_empty() {
            return;
        }
        let name = |form: ew_api::output::Uuid| {
            forms
                .iter()
                .find(|(id, _)| *id == form)
                .map_or_else(|| form.to_string(), |(_, n)| n.clone())
        };
        let mut used: Vec<ew_api::output::Uuid> = blocks.iter().map(|(_, f)| *f).collect();
        used.sort_unstable();
        used.dedup();
        let value = match used.as_slice() {
            [one] => RowValue::One {
                json: Value::String(one.to_string()),
                text: name(*one),
            },
            many => {
                let mut texts: Vec<String> = many.iter().map(|f| name(*f)).collect();
                texts.sort();
                texts.truncate(8);
                RowValue::Varies {
                    count: many.len(),
                    texts,
                }
            }
        };
        for section in sheet.sections.iter_mut().filter(|s| s.kind == "project") {
            let Some(model) = section.rows.first().cloned() else {
                continue;
            };
            section.rows.push(PropRow {
                key: LISTS_FRAME_ROW.to_owned(),
                path: "lists.form".to_owned(),
                category: Category::Other,
                depth: 0,
                ty: FieldType::Link {
                    kind: "form".to_owned(),
                },
                value: value.clone(),
                actions: vec![RowAction::Edit],
                route: EditRoute::FieldsSet {
                    kind: "report_block".to_owned(),
                    path: "form".to_owned(),
                },
                identifier: false,
                source: None,
                named_reference: false,
                label: ew_api::Text::from(key!("field-project-lists-form")).into(),
                link: None,
                note: None,
                words: Vec::new(),
                ..model
            });
        }
    }

    /// Where the read-only row `key` of a generated page is changed: the
    /// Form row in Frame of the lists of the project's Properties; the columns, the caption and the legend line in List
    /// columns…, the rows of one's own in Custom rows… (each on the Output tab); every other row on the list's
    /// report block, selected in Properties. `None` for a row that is not a generated page's.
    pub fn row_offer(&self, key: &str) -> Option<crate::properties::RowOffer> {
        use crate::properties::RowOffer;
        let sheet = self.property_grid.sheet()?;
        let (section, row) = crate::properties::find_row(sheet, key)?;
        if section.kind != "report_block"
            || !matches!(row.provenance, crate::properties::Provenance::Generated { .. })
        {
            return None;
        }
        let on_output = |action: &'static str, label: Key<'static>| RowOffer {
            label: strings::format(key!("props-offer-on-output"), &[strings::text(label)]),
            steps: vec![(action, json!({}))],
        };
        let top = row.path.split(['.', '[']).next().unwrap_or_default();
        Some(match top {
            "form" => RowOffer {
                label: strings::text(key!("props-offer-lists-frame")).to_owned(),
                // Going to the row opens its topic where it is closed.
                steps: vec![
                    ("props.project", json!({})),
                    ("props.row", json!({ "to": LISTS_FRAME_ROW })),
                ],
            },
            "columns" | "caption" | "legend" => on_output(COLUMNS, key!("action-report-block-columns")),
            "added_rows" => on_output(ROWS, key!("action-report-block-rows")),
            _ => {
                let ids: Vec<String> = section.targets.iter().map(ToString::to_string).collect();
                RowOffer {
                    label: strings::text(key!("toast-show-block")).to_owned(),
                    steps: vec![("select.set", json!({ "ids": ids })), ("props.focus", json!({}))],
                }
            }
        })
    }

    /// Frame of the lists chosen: the form `value` (its ID) on every list's report block in one `fields.set`, and a
    /// toast that says so; `None` for another row.
    pub(in crate::shell) fn commit_lists_frame(&mut self, key: &str, value: &Value) -> Option<Outcome> {
        if key != LISTS_FRAME_ROW {
            return None;
        }
        let cmd = SetFields {
            kind: KindName::ReportBlock,
            targets: self
                .list_blocks()
                .iter()
                .map(|(b, _)| Id::from_uuid(*b))
                .collect(),
            path: "form".to_owned(),
            value: value.clone(),
            copies: Vec::new(),
        };
        let out = self.run_commit(&cmd);
        match &out {
            Outcome::Failed { message } => self.error_under_row(key.to_owned(), message.clone()),
            _ => {
                self.property_grid.edit = None;
                self.property_grid.error = None;
                self.property_grid.choices = None;
            }
        }
        if out == Outcome::Done {
            let name = self
                .project
                .as_ref()
                .and_then(|p| {
                    p.session
                        .frame_forms()
                        .iter()
                        .find(|(id, _)| Some(id.to_string().as_str()) == value.as_str())
                        .map(|(_, n)| crate::shell::text_words(n))
                })
                .unwrap_or_default();
            self.notify(strings::format(key!("toast-lists-frame"), &[&name]), true);
        }
        Some(out)
    }
}
