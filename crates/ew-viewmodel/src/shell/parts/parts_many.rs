// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many parts at once in Parts (doc 07 §5.9): several rows of the list selected (`parts.open {part, add}` toggles one,
//! `{part, range}` takes the rows from the open part to this one) show the fields they share on one sheet, each with
//! the value they all have or "mixed"; `parts.field` types a value into all of them; `parts.save` saves them together,
//! the card of what changes for the project naming how many parts and which fields before its Apply, one undo step;
//! `parts.discard` drops what was typed. `parts.export {path?}` writes the selected parts, or the open one, as a table
//! of their declared fields, which Import… reads back as the same.

use ew_api::output::{CsvOptions, Preset, Table, TableCell, TableColumn, TableRow};
use ew_api::parts::Lives;
use ew_api::{PartDraftError, PartSheet};
use serde_json::{Map, Value};

use super::part_dialog::{card_fields, draft_refusal};
use super::parts_place::lives_word;
use crate::key;
use crate::properties::PartCard;
use crate::shell::{Outcome, Prompt, ShellModel, failed, flag, string_param};
use crate::strings;

/// Several parts selected in the list, typed into together (doc 07 §5.9).
#[derive(Clone, PartialEq, Debug)]
pub struct ManySheet {
    /// The parts, as `parts.open` names them (`id:…`, `lib:…/…`), in the order they were selected.
    pub parts: Vec<String>,
    /// Each part's sheet and where it lives, in that order.
    pub sheets: Vec<(PartSheet, Lives)>,
    /// The fields they share, as the sheet names them, each with the text they all have or `None` ("mixed").
    pub fields: Vec<(String, Option<String>)>,
    /// Whether a value was typed since they were opened or saved.
    pub changed: bool,
    /// The refusal of the last Save or of a value, in words.
    pub error: Option<String>,
}

impl ManySheet {
    /// The parts that are not the person's to change (a starter part, a library he cannot write), by number.
    pub fn not_his(&self) -> Vec<String> {
        self.sheets
            .iter()
            .filter(|(_, l)| matches!(l, Lives::NotMine { .. }))
            .map(|(s, _)| s.text("part_number").to_owned())
            .collect()
    }

    /// A shared field in words: a cell of the Connections table by its pin and its column (`Pin 1 · Clamp`), else
    /// [`field_words`].
    pub fn words(&self, field: &str) -> String {
        let cell = field
            .split_once('[')
            .and_then(|(table, rest)| rest.split_once("].").map(|(row, column)| (table, row, column)));
        let pin = cell.and_then(|(table, row, column)| {
            let key = self
                .sheets
                .first()?
                .0
                .table(table)?
                .keys
                .get(row.parse::<usize>().ok()?)?;
            Some((key.clone(), field_words(&format!("{table}[].{column}"))))
        });
        match pin {
            Some((pin, column)) => strings::format(key!("parts-many-cell"), &[&pin, &column]),
            None => field_words(field),
        }
    }

    /// Each part's number and where it lives in words.
    pub fn numbers(&self) -> Vec<(String, String)> {
        self.sheets
            .iter()
            .map(|(s, l)| (s.text("part_number").to_owned(), lives_word(l)))
            .collect()
    }
}

/// A field of a sheet in words: a declared field's word, a named technical value's, else the name.
pub fn field_words(field: &str) -> String {
    let path = match field.strip_prefix("tech:") {
        Some(key) => format!("tech_data.{key}"),
        None => field.to_owned(),
    };
    ew_api::part_fields::field(&path).map_or_else(
        || field.to_owned(),
        |f| strings::render(&ew_api::part_fields::word(f.word)),
    )
}

impl ShellModel {
    /// The parts selected together, while there are several.
    pub fn many_sheet(&self) -> Option<&ManySheet> {
        self.parts_place.as_deref()?.many.as_deref()
    }

    /// The sheet of the part `param` names (`id:…`, `lib:…/…`).
    fn sheet_named(&self, param: &str) -> Option<PartSheet> {
        let session = self.parts_session()?;
        if let Some(id) = param.strip_prefix("id:") {
            return session.part_draft(id.parse().ok()?).ok();
        }
        let (library, item) = param.strip_prefix("lib:")?.split_once('/')?;
        session
            .library_part_draft(library.parse().ok()?, item.parse().ok()?)
            .ok()
    }

    /// The open part as `parts.open` names it, where the list does not show it (a search that leaves it out): the
    /// project's copy where the project holds it, else the library's item.
    fn sheet_param(&self, sheet: &PartSheet) -> Option<String> {
        let session = self.parts_session()?;
        if session.part_draft(sheet.copy).is_ok() {
            return Some(format!("id:{}", sheet.copy));
        }
        sheet
            .source
            .map(|(library, item)| format!("lib:{library}/{item}"))
    }

    /// `parts.open {part, add?, range?}` of a row of the list with Ctrl (`add`, the part in or out of the selection) or
    /// Shift (`range`, the rows from the open part to it, in the list's order): two or more parts make the sheet of
    /// many; one left opens as its own sheet.
    pub(in crate::shell) fn select_many(&mut self, part: &str, range: bool) -> Outcome {
        let Some(place) = self.parts_place.as_deref() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        if place.sheet.as_ref().is_some_and(|o| o.changed) || place.many.as_ref().is_some_and(|m| m.changed) {
            return Outcome::refused(key!("reason-parts-unsaved"));
        }
        let mut chosen: Vec<String> = match (&place.many, &place.sheet) {
            (Some(m), _) => m.parts.clone(),
            (None, Some(open)) => place
                .found
                .iter()
                .find(|f| f.copy == open.sheet.copy)
                .map(ew_api::parts::PartFound::param)
                .or_else(|| self.sheet_param(&open.sheet))
                .into_iter()
                .collect(),
            (None, None) => Vec::new(),
        };
        // The rows as the list shows them: a range takes no row the list does not show between its ends.
        let order = place.shown_order();
        if range {
            let from = chosen.last().and_then(|c| order.iter().position(|o| o == c));
            let to = order.iter().position(|o| o == part);
            match (from, to) {
                (Some(a), Some(b)) => {
                    for p in &order[a.min(b)..=a.max(b)] {
                        if !chosen.contains(p) {
                            chosen.push(p.clone());
                        }
                    }
                }
                _ => chosen.push(part.to_owned()),
            }
        } else if let Some(i) = chosen.iter().position(|c| c == part) {
            chosen.remove(i);
        } else {
            chosen.push(part.to_owned());
        }
        match chosen.as_slice() {
            [] => {
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.many = None;
                    place.sheet = None;
                }
                Outcome::Done
            }
            [one] => {
                let one = one.clone();
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.many = None;
                }
                self.dispatch("parts.open", &serde_json::json!({ "part": one }))
            }
            _ => self.open_many(chosen),
        }
    }

    /// The sheet of many of the parts `chosen`.
    fn open_many(&mut self, chosen: Vec<String>) -> Outcome {
        let mut sheets = Vec::new();
        for c in &chosen {
            let Some(sheet) = self.sheet_named(c) else {
                return Outcome::refused(key!("reason-part-edit-target"));
            };
            let lives = self.parts_session().map_or(Lives::New, |s| s.sheet_lives(&sheet));
            sheets.push((sheet, lives));
        }
        let plain: Vec<PartSheet> = sheets.iter().map(|(s, _)| s.clone()).collect();
        let fields = ew_api::parts_many::shared_fields(&plain);
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.sheet = None;
            place.asking = None;
            place.many = Some(Box::new(ManySheet {
                parts: chosen,
                sheets,
                fields,
                changed: false,
                error: None,
            }));
        }
        Outcome::Done
    }

    /// `parts.field` on the sheet of many: the value goes to every part, and the shared field reads it; a text that
    /// does not read is said under the sheet, and none of the parts takes it.
    pub(in crate::shell) fn many_field(&mut self, field: &str, value: &str) -> Outcome {
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let session = &*session;
        let Some(many) = place.many.as_deref_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let not_his = many.not_his();
        if !not_his.is_empty() {
            return Outcome::Refused {
                reason: strings::keyed(
                    key!("reason-parts-many-not-yours"),
                    vec![ew_api::TextArg::Plain(not_his.join(", "))],
                ),
            };
        }
        if !many.fields.iter().any(|(f, _)| f == field) {
            return failed(key!("error-part-field"), &[field]);
        }
        let mut sheets: Vec<PartSheet> = many.sheets.iter().map(|(s, _)| s.clone()).collect();
        for s in &mut sheets {
            match session.set_draft_field(s, field, value) {
                Ok(()) => {}
                Err(PartDraftError::Field(m)) => {
                    let words = strings::format(
                        key!("part-form-message"),
                        &[&many.words(field), &strings::render(&m.text)],
                    );
                    many.error = Some(words.clone());
                    return Outcome::Failed { message: words };
                }
                Err(e) => return draft_refusal(e),
            }
        }
        for ((s, _), new) in many.sheets.iter_mut().zip(sheets) {
            *s = new;
        }
        let plain: Vec<PartSheet> = many.sheets.iter().map(|(s, _)| s.clone()).collect();
        many.fields = ew_api::parts_many::shared_fields(&plain);
        many.changed = true;
        many.error = None;
        Outcome::Done
    }

    /// Save of the sheet of many (Save, or Keep in my parts and save where parts only in this project are among them):
    /// one Save of them all ([`ShellModel::save_own`]): the parts of My parts as their next versions, the parts only
    /// in this project kept in My parts with the values typed, and the parts only in this project that any of them
    /// names kept once with them. A part that is not his is refused in words that name it.
    pub(in crate::shell) fn save_many(&mut self, confirm: bool) -> Outcome {
        let Some(many) = self.many_sheet() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let not_his = many.not_his();
        if !not_his.is_empty() {
            return Outcome::Refused {
                reason: strings::keyed(
                    key!("reason-parts-many-not-yours"),
                    vec![ew_api::TextArg::Plain(not_his.join(", "))],
                ),
            };
        }
        let sheets: Vec<PartSheet> = many.sheets.iter().map(|(s, _)| s.clone()).collect();
        let title = strings::counted(crate::count_key!("parts-many-title"), sheets.len(), Vec::new());
        let said = strings::format_count(crate::count_key!("parts-many-saved"), sheets.len());
        match self.save_own(&sheets, (&title, said), confirm) {
            Ok(out) => out,
            Err((i, e)) => {
                let number = sheets
                    .get(i)
                    .map(|s| s.text("part_number").to_owned())
                    .unwrap_or_default();
                let out = draft_refusal(e);
                let why = match &out {
                    Outcome::Refused { reason } => strings::render(reason),
                    Outcome::Failed { message } => message.clone(),
                    Outcome::Done => String::new(),
                };
                let message = strings::format(key!("parts-many-refused"), &[&number, &why]);
                if let Some(m) = self
                    .parts_place
                    .as_deref_mut()
                    .and_then(|p| p.many.as_deref_mut())
                {
                    m.error = Some(message.clone());
                }
                Outcome::Failed { message }
            }
        }
    }

    /// One Save of parts of his own, one or several (doc 07 §3.1, §5.4): planned first
    /// ([`ew_api::Session::own_parts_save`]). Where the project's change alters what is drawn or connected
    /// ([`ew_api::UpdatePlan::asks_first`]) and `confirm` is off, nothing is written: the window asks in a dialog
    /// ([`Dialog::SavePart`]) whose yes is this Save with `confirm`, and a script is refused in words that say what it
    /// would change. Else My parts is written and the project's step committed at once, one undo step; the toast says
    /// what was saved and which devices have the change. `title` heads the question, `said` is the toast of several.
    pub(in crate::shell) fn save_own(
        &mut self,
        sheets: &[PartSheet],
        (title, said): (&ew_api::Text, String),
        confirm: bool,
    ) -> Result<Outcome, (usize, PartDraftError)> {
        let (Some(session), _) = self.parts_session_mut() else {
            return Ok(Outcome::Done);
        };
        let refs: Vec<&PartSheet> = sheets.iter().collect();
        let save = session.own_parts_save(&refs)?;
        // What the project would refuse is known from the plan before anything is written: the question says it, and
        // a confirmed Save is refused as well, so My parts and the project never differ.
        if let Some(plan) =
            (save.plan.as_ref()).filter(|p| p.asks_first() && (!confirm || p.refused.is_some()))
        {
            let card = self.own_save_card(sheets, title, plan, &save.with);
            return Ok(self.ask_save(card, confirm));
        }
        // A project open read-only would refuse its step after My parts was written: refused before, in words.
        if (save.plan.is_some() || save.command.is_some()) && self.has_project() && !self.is_writable() {
            return Ok(Outcome::refused(key!("reason-parts-save-read-only")));
        }
        if let (Some(session), _) = self.parts_session_mut() {
            session.write_own_save(&save).map_err(|e| (0, e))?;
        }
        self.libraries_changed();
        // Where the project holds them, its step is the plan's; else the step that moves the kept parts' uses.
        let command = save
            .plan
            .as_ref()
            .map(|p| p.command.clone())
            .or_else(|| save.command.clone());
        let out = command.as_ref().map_or(Outcome::Done, |c| self.run_commit(c));
        if out == Outcome::Done {
            let devices: Vec<String> = (save.plan.iter())
                .flat_map(|p| &p.devices)
                .map(|d| self.tag_of(d.as_uuid()))
                .collect();
            let title = strings::render(title);
            let said = match (sheets.len(), save.plan.is_some()) {
                (1, true) if devices.is_empty() => {
                    strings::format(key!("parts-saved-mine-unused"), &[&title])
                }
                (1, true) => strings::render(&strings::counted(
                    crate::count_key!("parts-saved-mine-project"),
                    devices.len(),
                    vec![
                        ew_api::TextArg::Plain(title),
                        ew_api::TextArg::Plain(devices.join(", ")),
                    ],
                )),
                _ => said,
            };
            self.own_saved(&save, Some(said), command.is_some());
            return Ok(out);
        }
        // My parts was written and the project's step was refused: said as it stands, with the way on.
        let why = match &out {
            Outcome::Refused { reason } => strings::render(reason),
            Outcome::Failed { message } => message.clone(),
            Outcome::Done => String::new(),
        };
        let title = strings::render(title);
        let names: Vec<&str> = std::iter::once(title.as_str())
            .chain(save.with.iter().map(String::as_str))
            .collect();
        let message = strings::format(key!("parts-saved-project-refused"), &[&names.join(", "), &why]);
        self.parts_refresh();
        Ok(Outcome::Failed { message })
    }

    /// What a Save of his own parts changes in the project, in the words of the sheet ([`PartCard`]): the question's body.
    fn own_save_card(
        &self,
        sheets: &[PartSheet],
        title: &ew_api::Text,
        plan: &ew_api::UpdatePlan,
        with: &[String],
    ) -> PartCard {
        let session = self.parts_session();
        // Where several copies change, each field is named with its part ("DL-2.5 · Mounts on").
        let several = plan.copies.len() > 1;
        let fields = plan
            .copies
            .iter()
            .flat_map(|c| {
                let number = (sheets.iter())
                    .find(|s| several && s.copy == c.copy)
                    .map(|s| s.text("part_number").to_owned());
                card_fields(session, &c.fields)
                    .into_iter()
                    .map(move |(word, old, new)| match &number {
                        Some(n) => (
                            strings::keyed(key!("part-card-field-of"), vec![n.as_str().into(), word.into()]),
                            old,
                            new,
                        ),
                        None => (word, old, new),
                    })
            })
            .collect();
        PartCard {
            blocked: plan.refused.clone(),
            title: title.clone(),
            fields,
            devices: self.device_words(plan.devices.iter().map(|d| d.as_uuid())),
            pins: self.pin_lines(plan.pins.iter().map(|(d, c)| (d.as_uuid(), c))),
            removed: plan.bom_removed.clone(),
            added: plan.bom_added.clone(),
            changed: plan.bom_changed.clone(),
            drawn: self.drawing_lines(plan.drawn.iter().map(|(d, c)| (d.as_uuid(), c)), &plan.kept),
            boxes: [
                self.box_words(&plan.boxes),
                self.symbol_words(&plan.symbols),
                self.own_symbol_words(&plan.own_symbols),
            ]
            .concat(),
            lost: plan.lost.clone(),
            kept: with.to_vec(),
            fork: false,
            saves: sheets.iter().map(|s| s.text("part_number").to_owned()).collect(),
            held: (sheets.iter())
                .filter(|s| plan.copies.iter().any(|c| c.copy == s.copy))
                .map(|s| s.text("part_number").to_owned())
                .collect(),
        }
    }

    /// The devices `devices` (by their IDs) in words, by their tags.
    pub(in crate::shell) fn device_words(
        &self,
        devices: impl IntoIterator<Item = ew_api::output::Uuid>,
    ) -> Vec<String> {
        devices.into_iter().map(|d| self.tag_of(d)).collect()
    }

    /// A Save that changes what is drawn or connected: asked in a dialog in the window ([`Dialog::SavePart`]), refused
    /// in words to a script, which answers it with `parts.save {confirm: true}`. A change the project refuses
    /// ([`PartCard::blocked`]) is said in the dialog in the error colour, its button greyed, and refused in the same
    /// words to a script and to a `confirm`ed Save.
    pub(in crate::shell) fn ask_save(&mut self, card: PartCard, confirm: bool) -> Outcome {
        let blocked = card.blocked_words();
        if let (true, Some(why)) = (confirm, &blocked) {
            return Outcome::Failed { message: why.clone() };
        }
        match (self.mode, blocked) {
            (crate::shell::Mode::Gui, blocked) => {
                let out = self.open_dialog(crate::shell::Dialog::SavePart(Box::new(card)));
                // Refused, with the question open: its words stand beside the greyed button.
                match blocked {
                    Some(why) => {
                        self.say_refusal(why.clone());
                        Outcome::Refused {
                            reason: ew_api::Text::bare(ew_api::TextArg::Plain(why)),
                        }
                    }
                    None => out,
                }
            }
            (crate::shell::Mode::Headless, Some(why)) => Outcome::Failed { message: why },
            (crate::shell::Mode::Headless, None) => Outcome::Refused {
                reason: strings::keyed(
                    key!("reason-parts-save-asks"),
                    vec![ew_api::TextArg::Plain(
                        crate::dialogs::save_part_lines(&card).join(" "),
                    )],
                ),
            },
        }
    }

    /// After a Save of his own parts is written and committed: the toast `said` with the parts kept with them, the
    /// list again, and the sheet of several over the kept parts.
    fn own_saved(&mut self, save: &ew_api::parts_many::OwnSave, said: Option<String>, undo: bool) {
        if let Some(place) = self.parts_place.as_deref_mut() {
            if let Some(open) = place.sheet.as_mut() {
                open.changed = false;
            }
            if let Some(m) = place.many.as_deref_mut() {
                m.changed = false;
            }
        }
        let kept = (!save.with.is_empty())
            .then(|| strings::format(key!("parts-saved-kept"), &[&save.with.join(", ")]));
        let text = match (said, kept) {
            (Some(s), Some(k)) => Some(format!("{s} {k}")),
            (s, k) => s.or(k),
        };
        if let Some(text) = text {
            self.notify(text, undo);
        }
        if let Some(m) = self
            .parts_place
            .as_deref_mut()
            .and_then(|p| p.many.as_deref_mut())
        {
            for p in &mut m.parts {
                if let Some((_, to)) = save.moved.iter().find(|(from, _)| *p == format!("id:{from}")) {
                    *p = format!("id:{to}");
                }
            }
        }
        if self.many_sheet().is_some() {
            let _ = self.reopen_many();
        }
        self.parts_refresh();
    }
    /// The sheet of many read again from where the parts live now (after a Save, a Discard).
    pub(in crate::shell) fn reopen_many(&mut self) -> Outcome {
        let Some(parts) = self.many_sheet().map(|m| m.parts.clone()) else {
            return Outcome::Done;
        };
        self.open_many(parts)
    }

    /// `parts.export {path?}` (Export as a table… of Parts, doc 07 §5.9): the selected parts, else the open one, as a
    /// table of their declared fields in the window's words, a CSV or a workbook by the file's extension; without
    /// `path` the window's file dialog asks. Import… reads it back as the same.
    pub(crate) fn act_parts_export(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => std::path::PathBuf::from(path),
            // The native save dialog asks about an existing file itself, so its answer carries `replace`.
            Ok(None) => {
                let mut rest = p.clone();
                rest.insert("replace".to_owned(), Value::Bool(true));
                return self.need_path("parts.export", Prompt::SaveTable, "path", &rest);
            }
        };
        // The parts as they are saved: what was typed and not saved is not in the file, and the toast says so.
        let (named, typed): (Vec<String>, bool) = match (
            self.many_sheet(),
            self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()),
        ) {
            (Some(m), _) => (m.parts.clone(), m.changed),
            (None, Some(open)) if !open.sheet.new => {
                (self.sheet_param(&open.sheet).into_iter().collect(), open.changed)
            }
            _ => return Outcome::refused(key!("reason-no-part-open")),
        };
        let Some(sheets) = named
            .iter()
            .map(|n| self.sheet_named(n))
            .collect::<Option<Vec<PartSheet>>>()
            .filter(|s| !s.is_empty())
        else {
            return Outcome::refused(key!("reason-part-edit-target"));
        };
        if path.exists() && !flag(p, "replace") {
            return Outcome::refused(key!("reason-file-exists"));
        }
        let columns = ew_api::parts_many::table_columns(&sheets);
        let header = |member: &str| {
            let plain = super::parts::PartsMap::member_text(member, "");
            match ew_api::part_fields::field(member) {
                // The identity's fields by their word alone ("Part number"), the others with their group.
                Some(f) if f.group == ew_api::part_fields::Group::Identity => {
                    strings::render(&ew_api::part_fields::word(f.word))
                }
                _ => plain,
            }
        };
        let table = Table {
            name: strings::text(key!("parts-title")).to_owned(),
            key: "parts".to_owned(),
            columns: columns
                .iter()
                .map(|(m, _)| TableColumn {
                    key: m.clone(),
                    label: header(m),
                    cell: ew_api::output::CellType::Text,
                    editable: false,
                })
                .collect(),
            rows: (0..sheets.len())
                .map(|i| TableRow {
                    id: Some(sheets[i].text("part_number").to_owned()),
                    heading: false,
                    cells: columns
                        .iter()
                        .map(|(_, t)| TableCell::Text(t[i].clone()))
                        .collect(),
                })
                .collect(),
        };
        let xlsx = path
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("xlsx"));
        let bytes = if xlsx {
            // No creation date, as the navigators' tables without `SOURCE_DATE_EPOCH`.
            let Some(meta) = self.parts_session().map(|s| s.workbook_meta(None)) else {
                return Outcome::refused(key!("reason-no-parts-place"));
            };
            match ew_api::output::xlsx(std::slice::from_ref(&table), &meta) {
                Ok(b) => b,
                Err(e) => return failed(key!("error-export"), &[&e.to_string()]),
            }
        } else {
            ew_api::output::table_csv(&table, &CsvOptions::preset(Preset::Rfc4180)).into_bytes()
        };
        // All or nothing: the file is written beside and then renamed over the target.
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let part = crate::jobs::sibling_of(&path, &name);
        let written = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &path));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&part);
            return failed(key!("error-export"), &[&e.to_string()]);
        }
        let said = if typed {
            crate::count_key!("parts-exported-saved")
        } else {
            crate::count_key!("parts-exported")
        };
        let folder = path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        let text = strings::format_counted(said, sheets.len(), &[&name]);
        self.notify_written(text, "edit", (path, 1), folder);
        Outcome::Done
    }
}

impl PartCard {
    /// The project's refusal of a Save's change as Save's question says it ([`PartCard::blocked`]): the command's words in
    /// the window's language, a sentence that starts with a capital; `None` where the project takes the change.
    pub fn blocked_words(&self) -> Option<String> {
        self.blocked.as_ref().map(|e| {
            let words = crate::shell::tools::command_error_words(e);
            let mut chars = words.chars();
            chars
                .next()
                .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
        })
    }
}
