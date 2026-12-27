// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing a row of the Properties pane: the editor opened with its value's text, its options, what is typed, Escape and Enter.

use super::{SURFACE_ROW, form_choices, grid_choices};
use crate::key;
use crate::properties::{
    ChoiceKind, Choices, EditBuffer, PropRow, RowAction, RowValue, SheetSection, is_derived,
};
use crate::properties::{GRID_ROW, STRIP_ROW, STYLE_ROW};
use crate::shell::navigation::{Focus, bump};
use crate::shell::properties::State;
use crate::shell::typed::Field;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Outcome, failed, flag, string_param};
use crate::strings;
use ew_api::commands::SetProjectSettings;
use ew_api::commands::{Command as _, DefineMedium, SetProfile};
use serde_json::{Map, Value, json};

impl Area<State> {
    /// `props.edit`: opens the editor of `row` (else the focused row) with its value's text.
    pub(crate) fn act_props_edit(&mut self, p: &Map<String, Value>) -> Outcome {
        // With `record` (its ID: a finding's Enter the length…) the sheet shows that record first.
        if let Some(record) = or_return!(string_param(p, "record")) {
            let out = self.act_select_set(&Map::from_iter([("ids".to_owned(), json!([record]))]));
            if out != Outcome::Done {
                return out;
            }
            self.sync_properties();
            self.focus = Some(Focus::Properties);
        }
        let key = or_return!(self.props_row_param(p));
        // The Potential row of a wire or an interruption point: Enter, F2 or a click types the potential's name on its
        // own row, where its type and voltage stand too: in this sheet, else in the potential's.
        if key.ends_with("/derived.potential")
            && self.props_find(&key).is_some_and(|(_, r)| r.source.is_some())
        {
            const NAME: &str = "potential_def/name";
            if self.props_find(NAME).is_none() {
                let out = self.props_go_to_source(&key);
                if out != Outcome::Done {
                    return out;
                }
            }
            return self.act_props_edit(&Map::from_iter([("row".to_owned(), NAME.into())]));
        }
        // A derived row edits its authored partner: Enter or F2 is its Override.
        let overrides = self.props_find(&key).is_some_and(|(_, r)| {
            !r.actions.contains(&RowAction::Edit) && r.actions.contains(&RowAction::Override)
        });
        if overrides {
            return self.row_action(&key, RowAction::Override);
        }
        // A heading is no value of its own: Enter or F2 goes to its first member row, whose closed topic opens (a page
        // line's Width stands in More, apart from its Stroke).
        if let Some(first) = self.first_member_row(&key) {
            self.ensure_row_visible(&first, true);
            self.property_grid.row = Some(first);
            self.property_grid.popup = None;
            return Outcome::Done;
        }
        self.begin_edit(&key, RowAction::Edit, None)
    }

    /// The first member row of the heading `key`, which offers no Edit of its own (`plug_b` over its part): the first on
    /// show, else the first of its section.
    fn first_member_row(&self, key: &str) -> Option<String> {
        let (section, heading) = self.props_find(key)?;
        if heading.actions.contains(&RowAction::Edit) {
            return None;
        }
        let below = |path: &str| {
            path.strip_prefix(heading.path.as_str())
                .is_some_and(|rest| rest.starts_with(['.', '[']))
        };
        let shown = self
            .properties_rows()
            .iter()
            .find(|r| r.section.key() == section.key() && below(&r.row.path))
            .map(|r| r.row.key.clone());
        shown.or_else(|| {
            section
                .rows
                .iter()
                .find(|r| below(&r.path))
                .map(|r| r.key.clone())
        })
    }

    /// Opens the editor of `key` for `action` (Edit or Override) with `buffer`, else the value's text.
    pub(super) fn begin_edit(&mut self, key: &str, action: RowAction, buffer: Option<String>) -> Outcome {
        self.ensure_row_visible(key, false);
        let Some((section, row)) = self.props_find(key) else {
            return failed(key!("error-no-row"), &[key]);
        };
        if let Some(out) = self.props_refusal(&section, &row, action) {
            // A wire's value its cable core gives says so under the row, where the person tried (click,
            // double-click and typing did nothing); its button goes to the cable.
            if let Some(tag) = self.cable_row(key) {
                return self
                    .failed_under_row(key, strings::keyed(key!("props-set-by-cable"), vec![tag.into()]));
            }
            // A generated page's row says under it why, with the button to where it is changed.
            if let (Some(_), Outcome::Failed { message }) = (self.row_offer(key), &out) {
                self.error_under_row(key.to_owned(), message.clone());
            }
            // Tips 2 and 3.
            self.tip_for_refused_row(&section, &row, &out);
            // A refusal says why once, under the row where the person tried: each key typed on a row that cannot be
            // edited is refused again, and a toast apiece stood fourteen deep for one Label (doc 16a P3). A script
            // still gets the refusal.
            if let Outcome::Refused { reason } = &out {
                self.error_under_row(key.to_owned(), reason.clone());
            }
            return out;
        }
        // A device's part is chosen in the part dialog, never typed (doc 07 §5.11): Enter, F2, a double click or typing
        // on its Parts row or a part use's Part row opens the dialog for that use; only emptying the Parts row (its
        // Clear) edits the row itself.
        if let Some(use_) = self.part_row_use(key)
            && buffer.as_deref().is_none_or(|b| !b.is_empty())
        {
            let mut params = Map::new();
            if let Some(i) = use_ {
                params.insert("use".to_owned(), json!(i));
            }
            return run_handler!(self, "part.choose", &params);
        }
        // A bus line's Cable and Plugs rows open its Cable form (doc 10 §2.7).
        if matches!(&row.route, crate::properties::EditRoute::Command { command } if command == "bus.cable") {
            return run_handler!(self, "bus.cable", &Map::new());
        }
        // Structured editors for company-standard JSON settings (doc 16 §9.2): no raw JSON text editing.
        if key
            .strip_prefix("project/settings.")
            .is_some_and(|member| ew_api::output::STANDARD_EDITORS.contains(&member))
        {
            return self.open_standard_editor(key, &row.value);
        }
        let shown = buffer.is_none();
        let buffer = match buffer {
            Some(b) => b,
            None => match (&row.value, self.mltext_object(&section, &row)) {
                // A multi-language value edits its source language's text inside the object.
                (_, Some(object)) => self.source_text(&object),
                // A connection point row edits its designation even when the display text carries " · not used".
                (RowValue::One { json, .. }, None)
                    if crate::properties::is_cp_row(&row)
                        && json.get("designation").and_then(Value::as_str).is_some() =>
                {
                    json.get("designation")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                }
                // A number the program words (a PLC module's Part use, by the name of the use) is typed as the number,
                // which its reader reads.
                (
                    RowValue::One {
                        json: Value::Number(n),
                        ..
                    },
                    None,
                ) if !row.words.is_empty() => n.to_string(),
                // The Connection grid is edited in its words ("4 mm"), as its choices show it.
                (RowValue::One { text, .. }, None) if row.key == GRID_ROW || row.key == STYLE_ROW => {
                    text.clone()
                }
                // A tagged value is edited in the words it shows where its parser reads them back or it is a bare
                // word (read back in either language, `enum_value_of`); a form that holds more starts on its word.
                (RowValue::One { json, text }, None)
                    if matches!(row.ty.inner(), crate::properties::FieldType::Variant(_)) =>
                {
                    let reads_back = self.project.as_ref().is_some_and(|p| {
                        p.session
                            .read_field_text(&section.kind, &row.path, text)
                            .is_ok_and(|parsed| parsed.value == *json)
                    });
                    // A form with one member of a plain type opens as it is typed (`Named page-based`); any other that
                    // holds more opens on its word, its members being rows of their own.
                    let plain_member = |tag: &String| match row.ty.inner() {
                        crate::properties::FieldType::Variant(forms) => forms.iter().any(|f| {
                            f.name == *tag
                                && f.payload
                                    .as_ref()
                                    .is_some_and(|p| !matches!(p, crate::properties::FieldType::Group(_)))
                        }),
                        _ => false,
                    };
                    match json {
                        Value::Object(m) if !reads_back && m.len() == 1 => m.keys().next().map_or_else(
                            || text.clone(),
                            |tag| {
                                if plain_member(tag) {
                                    text.replace(" \u{b7} ", " ")
                                } else {
                                    strings::field_choice_text(&section.kind, &row.path, tag)
                                }
                            },
                        ),
                        _ => text.clone(),
                    }
                }
                // Words that stand for no value (a screwed-in fitting's Tube number) are nothing to edit.
                (
                    RowValue::One {
                        json: Value::Null, ..
                    },
                    None,
                ) if !row.words.is_empty() => String::new(),
                // Every other editor opens on the words the row shows, which its typed reader reads back (a scale's `1:10`, a
                // length's `12.5 m`, an end's tag): no editor reads JSON, so none opens on it.
                (RowValue::One { text, .. }, None) => text.clone(),
                _ => String::new(),
            },
        };
        self.property_grid.row = Some(key.to_owned());
        self.property_grid.edit = Some(EditBuffer {
            row: key.to_owned(),
            initial: shown.then(|| buffer.clone()),
            buffer,
            typed: false,
        });
        self.property_grid.error = None;
        self.property_grid.tag_proposal = None;
        self.property_grid.choices = None;
        self.property_grid.popup = None;
        // A choice editor lists its options.
        if crate::properties::opens_choices(&row) {
            self.property_grid.choices = self.options(&section, &row, "", key);
        }
        Outcome::Done
    }

    /// The options of a choice editor for `row` matching `filter` (`Session::field_choices`).
    pub(super) fn options(
        &self,
        section: &SheetSection,
        row: &PropRow,
        filter: &str,
        key: &str,
    ) -> Option<Choices> {
        let p = self.project.as_ref()?;
        bump(&self.calls, |c| c.field_choices += 1);
        // A layout row lists the choices its sheet built (the device's parts, the turns, the
        // project's surfaces), each its own text.
        let mut details = Vec::new();
        // A frame row's choices: Shows', the text styles, the alignments.
        if let Some(items) = self.frame_row_choices(&row.key, filter) {
            return Some(Choices {
                row: key.to_owned(),
                items,
                details,
                kind: ChoiceKind::Options,
                index: None,
            });
        }
        let items: Vec<(String, Value)> = match (&row.route, row.ty.inner()) {
            _ if row.key == GRID_ROW => {
                let f = filter.to_lowercase();
                grid_choices()
                    .into_iter()
                    .filter(|(text, _)| text.to_lowercase().contains(&f))
                    .collect()
            }
            // A text's style by its name; choosing one commits the style's key.
            _ if row.key == STYLE_ROW => {
                let f = filter.to_lowercase();
                self.text_style_rows()
                    .into_iter()
                    .filter(|r| r.name.to_lowercase().contains(&f))
                    .map(|r| (r.name, Value::String(r.key)))
                    .collect()
            }
            // An address profile by its name, its reference as the secondary line; choosing one commits the
            // reference.
            (crate::properties::EditRoute::Command { command }, _) if command == SetProfile::NAME => {
                let f = filter.to_lowercase();
                let (items, refs): (Vec<_>, Vec<_>) = p
                    .session
                    .profile_choices()
                    .into_iter()
                    .filter(|(r, name)| name.to_lowercase().contains(&f) || r.to_lowercase().contains(&f))
                    .map(|(r, name)| ((name, Value::String(r.clone())), r))
                    .unzip();
                details = refs;
                items
            }
            // A tube's medium by its name; choosing one commits the medium's ID. While the project has none, the usual
            // media of New medium… (a list with one entry, New medium…, offered no ready medium), each made and
            // set in one step. None takes off the one the row shows. New medium… stands last.
            (crate::properties::EditRoute::Command { command }, _) if command == DefineMedium::NAME => {
                let f = filter.to_lowercase();
                let media = p.session.media();
                let of = strings::LengthOf::project(Some(&p.session));
                let usual = media
                    .is_empty()
                    .then(|| crate::shell::creation::medium_preset_choices(of));
                let none = (row.value != RowValue::Absent).then(|| {
                    (
                        strings::text(key!("choice-none")).to_owned(),
                        Value::String(String::new()),
                    )
                });
                media
                    .into_iter()
                    .map(|(id, name)| {
                        (
                            p.session.medium_text(id).map_or(name, |t| strings::render(&t)),
                            Value::String(id.to_string()),
                        )
                    })
                    .chain(usual.into_iter().flatten())
                    .chain(none)
                    .filter(|(name, _)| name.to_lowercase().contains(&f))
                    .chain([(
                        strings::text(key!("action-fluid-medium-new")).to_owned(),
                        Value::Null,
                    )])
                    .collect()
            }
            // A bus device's PLC: the project's PLCs by name, then New PLC…; choosing one runs Add to
            // PLC.
            (crate::properties::EditRoute::Command { command }, _) if command == "plc.add_to_plc" => {
                let f = filter.to_lowercase();
                p.session
                    .plc_config_projects()
                    .into_iter()
                    .filter(|(_, name)| name.to_lowercase().contains(&f))
                    .map(|(id, name)| (name, Value::String(id.to_string())))
                    .chain([(strings::text(key!("props-plc-new")).to_owned(), Value::Null)])
                    .collect()
            }
            // A terminal's strip: the project's strips and New strip, each by its ID.
            (crate::properties::EditRoute::Command { .. }, _) if row.key == STRIP_ROW => {
                let f = filter.to_lowercase();
                crate::navigators::strip_options(&p.session)
                    .into_iter()
                    .filter(|(_, tag)| tag.to_lowercase().contains(&f))
                    .map(|(id, tag)| (tag, Value::String(id)))
                    .collect()
            }
            // A page's section: the front matter, then the sections by number ("4 – Control"); choosing one moves the
            // page there (doc 03 §6). The choice is the section's number, empty for the front matter.
            (crate::properties::EditRoute::Command { command }, _)
                if command == <ew_api::commands::ReorderPages as ew_api::commands::Command>::NAME =>
            {
                let f = filter.to_lowercase();
                super::page_section_choices(&p.session)
                    .into_iter()
                    .filter(|(text, _)| text.to_lowercase().contains(&f))
                    .collect()
            }
            // The Surface row's choice is the surface, by its ID: two surfaces may read alike.
            (crate::properties::EditRoute::Command { .. }, _) if row.key == SURFACE_ROW => {
                let f = filter.to_lowercase();
                p.session
                    .surface_choices()
                    .into_iter()
                    .map(|(id, w)| (strings::render(&w), id))
                    .filter(|(w, _)| w.to_lowercase().contains(&f))
                    .map(|(w, id)| (w, Value::String(id.to_string())))
                    .collect()
            }
            (
                crate::properties::EditRoute::Command { .. },
                crate::properties::FieldType::Enum { options },
            ) => {
                let f = filter.to_lowercase();
                options
                    .iter()
                    .map(|o| {
                        (
                            crate::properties::command_choice_text(&row.path, o),
                            Value::String(o.clone()),
                        )
                    })
                    .filter(|(text, _)| text.to_lowercase().contains(&f))
                    .collect()
            }
            // A page's or a report block's form: the project's forms by name in the window's language.
            (_, crate::properties::FieldType::Link { kind }) if kind == "form" => {
                let f = filter.to_lowercase();
                form_choices(&p.session)
                    .into_iter()
                    .filter(|(_, name)| name.to_lowercase().contains(&f))
                    .map(|(id, name)| (name, Value::String(id.to_string())))
                    .collect()
            }
            // An enumerated row's choices (and a tagged value's bare words) are its words in the UI language,
            // filtered by those words.
            (
                _,
                ty @ (crate::properties::FieldType::Enum { .. } | crate::properties::FieldType::Variant(_)),
            ) => {
                let f = filter.to_lowercase();
                crate::properties::offered_words(&section.kind, &row.path, ty)
                    .into_iter()
                    .map(|o| {
                        let word = strings::field_choice_text(&section.kind, &row.path, o);
                        // A form with members is chosen with them at their defaults; a form that needs a member of a
                        // person's own puts its word and a space in the editor, which stays open for the member.
                        let value = match ty.inner() {
                            crate::properties::FieldType::Variant(_) => ty
                                .form_value(o)
                                .unwrap_or_else(|| Value::String(format!("{word} "))),
                            _ => Value::String(o.to_owned()),
                        };
                        (word, value)
                    })
                    .filter(|(text, _)| text.to_lowercase().contains(&f))
                    .collect()
            }
            // A colour's name stands under its code ("BK", "black"), in the window's language.
            _ => {
                let choices = p.session.field_choices(&section.kind, &row.path, filter);
                if choices.iter().any(|c| c.note.is_some()) {
                    details = (choices.iter())
                        .map(|c| c.note.as_ref().map(strings::render).unwrap_or_default())
                        .collect();
                }
                choices
                    .into_iter()
                    .map(|c| (strings::render(&c.text), c.value))
                    .collect()
            }
        };
        Some(Choices {
            row: key.to_owned(),
            items,
            details,
            kind: ChoiceKind::Options,
            index: None,
        })
    }

    /// The stored language object of a multi-language row, if its value is one: the row's own value, or a derived
    /// row's authored partner's.
    pub(super) fn mltext_object(
        &self,
        section: &SheetSection,
        row: &PropRow,
    ) -> Option<serde_json::Map<String, Value>> {
        if !matches!(row.ty.inner(), crate::properties::FieldType::MlText) {
            return None;
        }
        let value = if is_derived(row) {
            self.props_find(&format!("{}/{}", section.kind, row.path))
                .map(|(_, r)| r.value)?
        } else {
            row.value.clone()
        };
        match value {
            RowValue::One {
                json: Value::Object(m),
                ..
            } => Some(m),
            _ => None,
        }
    }

    /// The language a field of a language object opens on and writes (`ew_api::output::table_edit::opened_language`):
    /// the project's source language (the sheet's first language) where the object holds it, else the object's first.
    pub(super) fn source_language(&self, object: &serde_json::Map<String, Value>) -> String {
        let sheet = self.property_grid.sheet();
        ew_api::output::table_edit::opened_language(
            object,
            sheet.and_then(|s| s.languages.first()).map(String::as_str),
        )
    }

    /// The text of a language object in the language its field opens on.
    pub(super) fn source_text(&self, object: &serde_json::Map<String, Value>) -> String {
        let lang = self.source_language(object);
        object
            .get(&lang)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    /// `props.input`: the whole buffer; on a focused editable row that is not editing it starts the edit.
    pub(crate) fn act_props_input(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "text") {
            Err(e) => return e,
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
        };
        let row = match &self.property_grid.edit {
            Some(edit) => edit.row.clone(),
            None => {
                let Some(key) = self.properties_row() else {
                    return Outcome::refused(key!("reason-no-row"));
                };
                let started = self.begin_edit(&key, RowAction::Edit, Some(String::new()));
                if started != Outcome::Done {
                    return started;
                }
                key
            }
        };
        self.edited(&text);
        self.hold_row_text(row, &text);
        Outcome::Done
    }

    /// From here the shell holds `text` as typed in the row `row`, as a text typed in the window (doc 16 §4.9.1, T1).
    pub(super) fn hold_row_text(&mut self, row: String, text: &str) {
        if let Some((section, r)) = self.props_find(&row) {
            let field = Field::Property {
                of: self.sheet_records(),
                row,
            };
            self.hold_typed(field, text, &crate::properties::row_label(&section, &r));
        }
    }

    /// The text of the row `row` as a person types it in its field: the edit's buffer, whose list of choices follows it.
    /// The edit opens where it was closed over a refused text.
    pub(in crate::shell) fn property_typed(&mut self, row: &str, text: &str) {
        if !self.edits(row) && self.open_for_text(row, String::new()) != Outcome::Done {
            return;
        }
        self.edited(text);
    }

    /// Whether the edit open is `row`'s.
    fn edits(&self, row: &str) -> bool {
        (self.property_grid.edit.as_ref()).is_some_and(|e| e.row == row)
    }

    /// Opens the edit of `row` on `buffer`, a derived row's as its Override.
    fn open_for_text(&mut self, row: &str, buffer: String) -> Outcome {
        let overrides = self.props_find(row).is_some_and(|(_, r)| {
            !r.actions.contains(&RowAction::Edit) && r.actions.contains(&RowAction::Override)
        });
        let action = if overrides {
            RowAction::Override
        } else {
            RowAction::Edit
        };
        self.begin_edit(row, action, Some(buffer))
    }

    /// The open edit's buffer is `text`: its refusal goes, and a choice editor filters its options by it.
    fn edited(&mut self, text: &str) {
        if let Some(e) = &mut self.property_grid.edit {
            text.clone_into(&mut e.buffer);
            e.typed = true;
        }
        self.property_grid.error = None;
        self.property_grid.tag_proposal = None;
        // A choice editor filters its options by the buffer; other choices go.
        let options = self
            .property_grid
            .choices
            .as_ref()
            .is_some_and(|c| c.kind == ChoiceKind::Options);
        self.property_grid.choices = None;
        if options
            && let Some(row_key) = self.property_grid.edit.as_ref().map(|e| e.row.clone())
            && let Some((section, row)) = self.props_find(&row_key)
        {
            self.property_grid.choices = self.options(&section, &row, text, &row_key);
        }
    }

    /// `props.cancel {row?}` (Escape in the field, of row `row`): the stored value comes back.
    pub(crate) fn act_props_cancel(&mut self, p: &Map<String, Value>) -> Outcome {
        let row = p.get("row").and_then(Value::as_str);
        let other = |open: &str| row.is_some_and(|row| row != open);
        if self.property_grid.edit.as_ref().is_some_and(|e| other(&e.row)) {
            return Outcome::Done;
        }
        self.property_grid.edit = None;
        self.property_grid.error = None;
        self.property_grid.tag_proposal = None;
        self.property_grid.choices = None;
        self.property_grid.popup = None;
        Outcome::Done
    }

    /// `props.commit {row?, text?, step?, confirm?}` (Enter, Tab, focus loss): the buffer, or `text`, which was typed for
    /// `row` and is taken there whatever the cursor did since, is parsed and committed. A value on show left as it was
    /// writes nothing; with `confirm` (Enter), or typed again, one that is only derived does
    /// ([`super::commit::confirms_potential`]). With `step` (Tab 1, Shift+Tab −1) the editor then opens on the next (the
    /// previous) row typed in, so that a sheet's fields are filled one after the other (a text typed after Tab replaced
    /// the one before in the same field).
    pub(crate) fn act_props_commit(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = p.get("text").and_then(Value::as_str);
        if let Some(row) = or_return!(string_param(p, "row"))
            && !self.edits(row)
        {
            let started = self.open_for_text(row, text.unwrap_or_default().to_owned());
            if started != Outcome::Done {
                return started;
            }
        }
        if let Some(text) = text
            && self.property_grid.edit.as_ref().is_some_and(|e| e.buffer != text)
        {
            self.edited(text);
        }
        let Some(edit) = self.property_grid.edit.clone() else {
            return Outcome::refused(key!("reason-not-editing"));
        };
        // The stored value's text committed unchanged: nothing to write (its display form need not parse back).
        let confirmed = (edit.typed || flag(p, "confirm"))
            && self
                .props_find(&edit.row)
                .is_some_and(|(section, row)| super::commit::confirms_potential(&section, &row, edit.typed));
        let out = if edit.initial.as_deref() == Some(edit.buffer.as_str()) && !confirmed {
            self.act_props_cancel(&Map::new())
        } else {
            self.commit_text(&edit.row, &edit.buffer, None)
        };
        let step = p.get("step").and_then(Value::as_i64).unwrap_or(0).signum();
        // A refusal, a proposal or a choice keeps its row.
        if step == 0
            || out != Outcome::Done
            || self.property_grid.edit.is_some()
            || self.property_grid.card().is_some()
        {
            return out;
        }
        match self.typed_row_after(&edit.row, step) {
            Some(next) => self.begin_edit(&next, RowAction::Edit, None),
            None => out,
        }
    }

    /// The row after `key` (`step` 1) or before it (−1) in the sheet's visible order whose value is typed in its
    /// field: one that can be edited now, not a checkbox and not a form's button. `None` at the sheet's end.
    fn typed_row_after(&self, key: &str, step: i64) -> Option<String> {
        let sheet = self.property_grid.sheet.clone()?;
        let rows = self.properties_rows();
        let here = rows.iter().position(|r| r.row.key == key)?;
        let typed = |i: usize| {
            let row = rows[i].row;
            let section = sheet
                .sections
                .iter()
                .find(|s| s.rows.iter().any(|r| r.key == row.key))?;
            let form = matches!(&row.route, crate::properties::EditRoute::Command { command } if command == "bus.cable");
            (row.actions.contains(&RowAction::Edit)
                && !matches!(row.ty.inner(), crate::properties::FieldType::Bool)
                && !form
                && self.props_refusal(section, row, RowAction::Edit).is_none())
            .then(|| row.key.clone())
        };
        if step > 0 {
            (here + 1..rows.len()).find_map(typed)
        } else {
            (0..here).rev().find_map(typed)
        }
    }

    /// `props.set`: `row`, `value` (the text as typed), optional `choice` (an index for an ambiguous value).
    pub(crate) fn act_props_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let key = or_return!(self.props_row_param(p));
        let value = match string_param(p, "value") {
            Err(e) => return e,
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["value"]),
        };
        // A device's part is not typed (doc 07 §5.11): the part dialog chooses it (`part.choose`, `part.pick`), a
        // script sends `part.assign`; emptying the Parts row stays its own edit.
        if self.part_row_use(&key).is_some() && !value.trim().is_empty() {
            return Outcome::refused(key!("reason-part-row-typed"));
        }
        let choice = match p.get("choice") {
            None => None,
            Some(v) => match v.as_u64().and_then(|i| usize::try_from(i).ok()) {
                Some(i) => Some(i),
                None => return failed(key!("error-bad-param"), &["choice"]),
            },
        };
        // A derived row sets its authored partner, as its Override does (Enter or F2 there, `props.edit`).
        let overrides = self.props_find(&key).is_some_and(|(_, r)| {
            !r.actions.contains(&RowAction::Edit) && r.actions.contains(&RowAction::Override)
        });
        let action = if overrides {
            RowAction::Override
        } else {
            RowAction::Edit
        };
        let started = self.begin_edit(&key, action, Some(value.clone()));
        if started != Outcome::Done {
            return started;
        }
        self.commit_text(&key, &value, choice)
    }

    /// The part use a device's Parts row or a use's Part row opens the part dialog for (doc 07 §5.11): `Some(Some(i))`
    /// for use `i` (the Part row of `parts[i]`, the Parts row of a device that has a part: its first), `Some(None)` for
    /// the Parts row of a device without one (the dialog adds it); `None` for any other row.
    fn part_row_use(&self, key: &str) -> Option<Option<usize>> {
        let (section, row) = self.props_find(key)?;
        if section.kind != "device" {
            return None;
        }
        if row.ty.is_part_uses() {
            let has_part = matches!(&row.value, RowValue::One { json, .. } if json.as_array().is_some_and(|a| !a.is_empty()));
            return Some(has_part.then_some(0));
        }
        let i = row
            .path
            .strip_prefix("parts[")?
            .strip_suffix("].part")?
            .parse()
            .ok()?;
        Some(Some(i))
    }

    /// Current JSON value of `project.settings.extra[member]`, if a project is open and holds it.
    fn project_setting_extra(&self, member: &str) -> Option<Value> {
        let project = self.project.as_ref()?;
        project
            .session
            .query()
            .project()
            .settings
            .extra
            .get(member)
            .cloned()
    }

    /// Opens a structured picker/form dialog for `project/settings.size_profile`, `colour_profile`, or `numbering`
    /// (doc 16 §9.2), pre-populated from the current value instead of raw JSON editing.
    fn open_standard_editor(&mut self, key: &str, current: &RowValue) -> Outcome {
        use crate::shell::{Dialog, FormDialog, FormField, choices};
        let member = key.strip_prefix("project/settings.").unwrap_or("");
        let owned = match current {
            RowValue::One { json, .. } => Some(json.clone()),
            _ => self.project_setting_extra(member),
        };
        let json = owned.as_ref().filter(|v| !v.is_null());
        let form = match key {
            "project/settings.size_profile" => {
                let mut control = "0.75".to_owned();
                let mut mains = "1.5".to_owned();
                if let Some(rows) = json.and_then(|v| v.get("rows")).and_then(Value::as_array) {
                    for r in rows {
                        let class = r.get("class").and_then(Value::as_str);
                        let csa = r.get("csa").and_then(Value::as_str);
                        if let (Some("control"), Some(c)) = (class, csa) {
                            control = c.to_owned();
                        } else if let (Some("mains"), Some(c)) = (class, csa) {
                            mains = c.to_owned();
                        }
                    }
                }
                // Kept with a point; the project's form writes them in the project's mark.
                if strings::LengthOf::project(self.project_session()).comma() {
                    control = ew_l10n::render::decimal_with_comma(&control);
                    mains = ew_l10n::render::decimal_with_comma(&mains);
                }
                let profile_value = if json.is_some() { "sample" } else { "default" };
                let options = [
                    ("sample", key!("choice-size-sample")),
                    ("default", key!("choice-size-default")),
                ]
                .into_iter()
                .map(|(v, k)| (v.to_owned(), strings::text(k).to_owned()))
                .collect();
                FormDialog {
                    action: "project.size_profile",
                    title_key: key!("wizard-field-size"),
                    ok_key: key!("dialog-apply"),
                    fields: vec![
                        FormField {
                            label: None,
                            name: "profile".into(),
                            label_key: key!("wizard-field-size"),
                            choices: &choices::NONE,
                            options,
                            value: profile_value.to_owned(),
                        },
                        FormField {
                            label: None,
                            name: "csa_control".into(),
                            label_key: key!("wizard-field-csa-control"),
                            choices: &choices::NONE,
                            options: Vec::new(),
                            value: control,
                        },
                        FormField {
                            label: None,
                            name: "csa_mains".into(),
                            label_key: key!("wizard-field-csa-mains"),
                            choices: &choices::NONE,
                            options: Vec::new(),
                            value: mains,
                        },
                    ],
                    error: None,
                    table: None,
                }
            }
            "project/settings.colour_profile" => {
                let current_key = json
                    .and_then(|v| v.get("key"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let selected = match current_key {
                    "" | "default" if json.is_none() => "default",
                    k if k.contains("60204") => "en60204-machine",
                    k if k.contains("60445") => "iec60445-installation",
                    "ew.sample" | "sample" => "sample",
                    _ => "custom",
                };
                let mut options: Vec<(String, String)> = [
                    ("sample", key!("choice-colour-sample")),
                    ("en60204-machine", key!("choice-colour-en60204-machine")),
                    (
                        "iec60445-installation",
                        key!("choice-colour-iec60445-installation"),
                    ),
                    ("default", key!("choice-colour-default")),
                ]
                .into_iter()
                .map(|(v, k)| (v.to_owned(), strings::text(k).to_owned()))
                .collect();
                if selected == "custom" {
                    let custom_label = json
                        .and_then(|v| v.get("name"))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .or((!current_key.is_empty()).then_some(current_key))
                        .unwrap_or("custom")
                        .to_owned();
                    options.insert(0, ("custom".to_owned(), custom_label));
                }
                FormDialog {
                    action: "project.colour_profile",
                    title_key: key!("wizard-field-colour"),
                    ok_key: key!("dialog-apply"),
                    fields: vec![FormField {
                        label: None,
                        name: "profile".into(),
                        label_key: key!("wizard-field-colour"),
                        choices: &choices::NONE,
                        options,
                        value: selected.to_owned(),
                    }],
                    error: None,
                    table: None,
                }
            }
            "project/settings.numbering" => {
                let default_key = json.and_then(|v| v.get("default")).and_then(Value::as_str);
                let schemes = json.and_then(|v| v.get("schemes")).and_then(Value::as_array);
                let scheme = schemes.and_then(|a| {
                    default_key
                        .and_then(|dk| {
                            a.iter()
                                .find(|s| s.get("key").and_then(Value::as_str) == Some(dk))
                        })
                        .or_else(|| a.first())
                });
                let device_format = scheme
                    .and_then(|s| s.get("format"))
                    .and_then(Value::as_str)
                    .unwrap_or("{page}{letter}{counter}")
                    .to_owned();
                let strip_format = scheme
                    .and_then(|s| s.get("rules"))
                    .and_then(Value::as_array)
                    .and_then(|a| {
                        a.iter().find(|r| {
                            r.get("select")
                                .and_then(|sel| sel.get("aspect"))
                                .and_then(Value::as_str)
                                == Some("strip")
                        })
                    })
                    .and_then(|r| r.get("format"))
                    .and_then(Value::as_str)
                    .unwrap_or("{letter}{page}{counter}")
                    .to_owned();
                FormDialog {
                    action: "project.numbering",
                    title_key: key!("wizard-step-numbering"),
                    ok_key: key!("dialog-apply"),
                    fields: vec![
                        FormField {
                            label: None,
                            name: "device_format".into(),
                            label_key: key!("wizard-field-device-format"),
                            choices: &choices::NONE,
                            options: Vec::new(),
                            value: device_format,
                        },
                        FormField {
                            label: None,
                            name: "strip_format".into(),
                            label_key: key!("wizard-field-strip-format"),
                            choices: &choices::NONE,
                            options: Vec::new(),
                            value: strip_format,
                        },
                    ],
                    error: None,
                    table: None,
                }
            }
            _ => return Outcome::Done,
        };
        self.open_dialog(Dialog::Form(form))
    }

    /// `project.size_profile {profile?, csa_control, csa_mains}`: validates canonical dot-decimal `Dec3`
    /// cross-sections and sets `project.settings.set { member: "size_profile" }` (`Whole::set_standard`),
    /// preserving all other rows, rules, and unknown additive members.
    pub(crate) fn act_project_size_profile(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "project.size_profile";
        if p.is_empty() && !self.in_form_of(ACTION) {
            return self.open_standard_editor("project/settings.size_profile", &RowValue::Absent);
        }
        let profile = match string_param(p, "profile") {
            Ok(v) => v.unwrap_or("sample").to_owned(),
            Err(e) => return e,
        };
        let value = if profile == "default" {
            Value::Null
        } else {
            let control = match string_param(p, "csa_control") {
                Ok(Some(v)) => v.to_owned(),
                Ok(None) => {
                    return self.form_failed(ACTION, strings::text(key!("wizard-error-csa")).to_owned());
                }
                Err(e) => return e,
            };
            let mains = match string_param(p, "csa_mains") {
                Ok(Some(v)) => v.to_owned(),
                Ok(None) => {
                    return self.form_failed(ACTION, strings::text(key!("wizard-error-csa")).to_owned());
                }
                Err(e) => return e,
            };
            let comma = strings::LengthOf::project(self.project_session()).comma();
            for typed in [&control, &mains] {
                if let Some(why) = ew_api::output::two_readings(typed, comma) {
                    return self.form_failed(ACTION, crate::shell::tools::rejected_words(&why));
                }
            }
            let Some(control) = crate::wizard::mm2_csa(&control, comma) else {
                return self.form_failed(ACTION, strings::text(key!("wizard-error-csa")).to_owned());
            };
            let Some(mains) = crate::wizard::mm2_csa(&mains, comma) else {
                return self.form_failed(ACTION, strings::text(key!("wizard-error-csa")).to_owned());
            };
            let existing = self.project_setting_extra("size_profile");
            patch_size_profile(existing, &control, &mains)
        };
        let out = self.set_standard(
            &SetProjectSettings {
                member: "size_profile".to_owned(),
                value,
                copies: Vec::new(),
            },
            key!("wizard-field-size"),
        );
        self.form_done(ACTION, out)
    }

    /// `project.colour_profile {profile}`: sets `project.settings.set { member: "colour_profile" }`
    /// (`Whole::set_standard`), preserving custom profiles when selected and carrying forward unknown top-level
    /// additive members.
    pub(crate) fn act_project_colour_profile(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "project.colour_profile";
        if p.is_empty() && !self.in_form_of(ACTION) {
            return self.open_standard_editor("project/settings.colour_profile", &RowValue::Absent);
        }
        let profile = match string_param(p, "profile") {
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => "default".to_owned(),
            Err(e) => return e,
        };
        let existing = self.project_setting_extra("colour_profile");
        let value = if profile == "custom" {
            existing.unwrap_or(Value::Null)
        } else {
            let mut draft = crate::wizard::Draft::default();
            if let Err(why) = draft.set("colour", &profile) {
                return self.form_failed(ACTION, why.words());
            }
            match draft.colour_value() {
                Some(mut fresh) => {
                    preserve_unknown_members(existing.as_ref(), &mut fresh);
                    fresh
                }
                None => Value::Null,
            }
        };
        let out = self.set_standard(
            &SetProjectSettings {
                member: "colour_profile".to_owned(),
                value,
                copies: Vec::new(),
            },
            key!("wizard-field-colour"),
        );
        self.form_done(ACTION, out)
    }

    /// `project.numbering {device_format, strip_format}`: validates formats with `wizard::format_refusal` and sets
    /// `project.settings.set { member: "numbering" }` (`Whole::set_standard`: a format that renames devices
    /// shows its card), patching only the default scheme's format and its strip rule.
    pub(crate) fn act_project_numbering(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "project.numbering";
        if p.is_empty() && !self.in_form_of(ACTION) {
            return self.open_standard_editor("project/settings.numbering", &RowValue::Absent);
        }
        let device_format = match string_param(p, "device_format") {
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => {
                return self.form_failed(ACTION, strings::text(key!("wizard-error-format")).to_owned());
            }
            Err(e) => return e,
        };
        let strip_format = match string_param(p, "strip_format") {
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => {
                return self.form_failed(ACTION, strings::text(key!("wizard-error-format")).to_owned());
            }
            Err(e) => return e,
        };
        // The refusal names the format refused, and the tags it makes where the check refuses them (as `settings.set`
        // says it): the form holds two.
        for (label, format) in [
            (key!("wizard-field-device-format"), &device_format),
            (key!("wizard-field-strip-format"), &strip_format),
        ] {
            let Some(why) = crate::wizard::format_refusal(format) else {
                continue;
            };
            let label = strings::text(label);
            let words = match ew_api::format_issue(format) {
                Some(ew_api::FormatIssue::NotDesignation { sample }) => {
                    strings::format(key!("numbering-format-refused-tags"), &[label, format, &sample])
                }
                _ => strings::format(
                    key!("numbering-format-refused"),
                    &[label, format, strings::text(why)],
                ),
            };
            return self.form_failed(ACTION, words);
        }
        let existing = self.project_setting_extra("numbering");
        let value = patch_numbering(existing, &device_format, &strip_format);
        let out = self.set_standard(
            &SetProjectSettings {
                member: "numbering".to_owned(),
                value,
                copies: Vec::new(),
            },
            key!("wizard-step-numbering"),
        );
        self.form_done(ACTION, out)
    }
}

/// Copies top-level keys present in `existing` that are not in `fresh` so additive future-format members survive.
fn preserve_unknown_members(existing: Option<&Value>, fresh: &mut Value) {
    let (Some(Value::Object(old)), Value::Object(new)) = (existing, fresh) else {
        return;
    };
    for (k, v) in old {
        if !new.contains_key(k) {
            new.insert(k.clone(), v.clone());
        }
    }
}

/// Patches only the `control` and `mains` rows' `"csa"` strings on `existing`, falling back to `Draft::size_value()`
/// when absent. Preserves all other rows, rules, and unknown additive members.
fn patch_size_profile(existing: Option<Value>, control: &str, mains: &str) -> Value {
    let mut base = match existing {
        Some(v) if v.is_object() => v,
        _ => {
            let mut draft = crate::wizard::Draft::default();
            let _ = draft.set("size", "sample");
            let _ = draft.set("csa_control", control);
            let _ = draft.set("csa_mains", mains);
            return draft.size_value().unwrap_or(Value::Null);
        }
    };
    let rows = base
        .as_object_mut()
        .expect("object")
        .entry("rows")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(arr) = rows.as_array_mut() {
        for (class, csa) in [("control", control), ("mains", mains)] {
            if let Some(row) = arr
                .iter_mut()
                .find(|r| r.get("class").and_then(Value::as_str) == Some(class))
                && let Some(obj) = row.as_object_mut()
            {
                obj.insert("csa".into(), Value::String(csa.to_owned()));
            } else {
                arr.push(json!({ "class": class, "csa": csa }));
            }
        }
    }
    base
}

/// Patches only the default scheme's `"format"` and its `select.aspect == "strip"` rule's `"format"` on `existing`,
/// falling back to `Draft::numbering_value()` when absent.
fn patch_numbering(existing: Option<Value>, device_format: &str, strip_format: &str) -> Value {
    let mut base = match existing {
        Some(v)
            if v.get("schemes")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty()) =>
        {
            v
        }
        _ => {
            let mut draft = crate::wizard::Draft::default();
            let _ = draft.set("device_format", device_format);
            let _ = draft.set("strip_format", strip_format);
            let mut fresh = draft.numbering_value();
            preserve_unknown_members(existing.as_ref(), &mut fresh);
            return fresh;
        }
    };
    let default_key = base.get("default").and_then(Value::as_str).map(str::to_owned);
    if let Some(schemes) = base.get_mut("schemes").and_then(Value::as_array_mut) {
        let target_idx = default_key
            .as_deref()
            .and_then(|dk| {
                schemes
                    .iter()
                    .position(|s| s.get("key").and_then(Value::as_str) == Some(dk))
            })
            .unwrap_or(0);
        if let Some(scheme) = schemes.get_mut(target_idx).and_then(Value::as_object_mut) {
            scheme.insert("format".into(), Value::String(device_format.to_owned()));
            let rules = scheme.entry("rules").or_insert_with(|| Value::Array(Vec::new()));
            if let Some(arr) = rules.as_array_mut() {
                if let Some(rule) = arr.iter_mut().find(|r| {
                    r.get("select")
                        .and_then(|sel| sel.get("aspect"))
                        .and_then(Value::as_str)
                        == Some("strip")
                }) && let Some(obj) = rule.as_object_mut()
                {
                    obj.insert("format".into(), Value::String(strip_format.to_owned()));
                } else {
                    arr.push(json!({
                        "select": { "aspect": "strip" },
                        "format": strip_format,
                    }));
                }
            }
        }
    }
    base
}
