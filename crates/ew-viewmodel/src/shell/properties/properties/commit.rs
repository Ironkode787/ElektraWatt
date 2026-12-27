// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Committing an edit of the Properties pane: a typed text or a value read, a layout row, a group's label, the pending edit and its card, a tag's proposal and rename, and the choices under a field.

use super::{GROUP_ROW, PRINTED_LABEL_ROW, TAG_ROW, form_choices, grid_choices, message_of, tag_edit_of};
use crate::key;
use crate::properties::{
    Card, ChoiceKind, Choices, Decision, PendingEdit, Popup, PropRow, Provenance, RowAction, RowMenuItem,
    RowValue, SheetSection, is_derived, kind_plural, member_path, policy,
};
use crate::properties::{GRID_ROW, STYLE_ROW};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::navigation::bump;
use crate::shell::properties::State;
use crate::shell::properties::dialogs::PropertiesCardOrigin;
use crate::shell::tools::Kept;
use crate::shell::typed::Field;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Outcome, failed};
use crate::strings;
use crate::strings::Key;
use crate::tools::PreviewState;
use ew_api::commands::SetStart;
use ew_api::commands::{
    AttachChildren, CentreThings, ClosePort, Command as _, DefineMedium, EditMedium, JoinDevice, KindName,
    MediumParam, MovePlacement, MoveTerminals, SetFields, SetManyFields, SetProjectSettings,
};
use ew_api::output::Id;
use ew_api::output::table_edit::compose_row;
use ew_api::output::{InputError, ParsedInput};
use ew_api::{AnyCommand, DynCommand, Exposure};
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};

/// Whether the value on show of `row`, typed or chosen again, is still a change: a potential's name, type or voltage
/// that comes from elsewhere (a pin's role, the flow) counts as typed when a person confirms it (doc 08 §14.4 rule 3).
/// Of the names on show only an interruption point's was given by a person; one the program made counts only as
/// `typed`.
pub(super) fn confirms_potential(section: &SheetSection, row: &PropRow, typed: bool) -> bool {
    section.kind == "potential_def"
        && !matches!(&row.value, RowValue::Absent)
        && matches!(&row.provenance, Provenance::Derived { via }
            if typed || row.path != "name" || via.key() == "via-interruption-point")
}

impl Area<State> {
    /// Parses `text` for row `key` and commits it (a choice index picks an ambiguous reading).
    pub(super) fn commit_text(&mut self, key: &str, text: &str, choice: Option<usize>) -> Outcome {
        let Some((section, row)) = self.props_find(key) else {
            return failed(key!("error-no-row"), &[key]);
        };
        // A person of the project (Designer, Checker…) names the party of that role.
        if let Some(out) = self.commit_person(&row.key, text) {
            return out;
        }
        // A frame row writes the title block: its text as typed, a choice by its words or its value.
        if let Some(value) = self.frame_typed_value(&row.key, text, choice)
            && let Some(out) = self.commit_frame_row(&row.key, &value)
        {
            return out;
        }
        // A field of the project's own writes its value list.
        if let Some(out) = self.commit_own_field(&row.key, text) {
            return out;
        }
        // Show wire numbers on the pages runs its own action, toast and all.
        if let Some(out) = self.commit_wire_numbers_row(&row.key, text) {
            return out;
        }
        // A terminal's Group row compiles through `Session::strip_edit`.
        if row.key == GROUP_ROW {
            return self.commit_group_label(&section, &row, text);
        }
        // A style typed by its name is that style.
        if row.key == STYLE_ROW
            && let Some(style) = self
                .text_style_rows()
                .into_iter()
                .find(|r| r.name.eq_ignore_ascii_case(text.trim()))
        {
            self.property_grid.choices = None;
            return self.commit_value(key, Value::String(style.key), text.to_owned(), Vec::new());
        }
        // A Connection grid typed in its words is that grid.
        if row.key == GRID_ROW
            && let Some((_, value)) = grid_choices()
                .into_iter()
                .find(|(words, _)| words.eq_ignore_ascii_case(text.trim()))
        {
            self.property_grid.choices = None;
            return self.commit_value(key, value, text.to_owned(), Vec::new());
        }
        // A form typed by its name in the window's language is that form.
        if matches!(row.ty.inner(), crate::properties::FieldType::Link { kind } if kind == "form")
            && let Some((id, _)) = self.project.as_ref().and_then(|p| {
                form_choices(&p.session)
                    .into_iter()
                    .find(|(_, name)| name.eq_ignore_ascii_case(text.trim()))
            })
        {
            self.property_grid.choices = None;
            return self.commit_value(key, Value::String(id.to_string()), text.to_owned(), Vec::new());
        }
        // A Surface typed in the window's words is that surface, by its ID.
        if row.key == super::SURFACE_ROW
            && let Some(id) = self.project.as_ref().and_then(|p| {
                p.session
                    .surface_choices()
                    .into_iter()
                    .find(|(_, w)| strings::render(w).eq_ignore_ascii_case(text.trim()))
                    .map(|(id, _)| id)
            })
        {
            return self.commit_layout_row(&section, &row, &id.to_string());
        }
        // A page's section typed in a choice's words moves the page there ([`Self::commit_value`] reads them).
        if matches!(&row.route, crate::properties::EditRoute::Command { command }
            if command == <ew_api::commands::ReorderPages as ew_api::commands::Command>::NAME)
        {
            self.property_grid.choices = None;
            return self.commit_value(
                key,
                Value::String(text.trim().to_owned()),
                text.to_owned(),
                Vec::new(),
            );
        }
        // A word of an enumerated row is read back as its stored word.
        let typed = crate::properties::enum_value_of(&section.kind, &row, text);
        // A potential's type that is none: the printed forms it takes, not the stored words.
        if section.kind == "potential_def"
            && row.path == "ptype"
            && let Some(Err(InputError::Invalid(_) | InputError::NotOneOf { .. })) = self
                .project_session()
                .map(|s| s.potential_values("ptype", &typed))
        {
            let why = crate::properties::not_one_of_words("potential_def", "ptype", text.trim(), &[]);
            return self.failed_under_row(row.key.clone(), why);
        }
        // A layout row compiles through `Session::layout_edit`.
        if matches!(row.route, crate::properties::EditRoute::Command { .. }) {
            return self.commit_layout_row(&section, &row, &typed);
        }
        // An existing device's tag proposes Join; the shown tag again builds no command.
        if row.key == TAG_ROW {
            if let Some(outcome) = self.propose_join(&section, key, text) {
                return outcome;
            }
            // Another device's tag that the symbol cannot join: the words say why it joins nothing (what that device has
            // free, what the symbol is); the tag is set as typed, a duplicate the checks then name.
            if let [device] = section.targets.as_slice()
                && let Some(m) = self
                    .project
                    .as_ref()
                    .and_then(|p| p.session.join_misfit(*device, text))
            {
                let free = if m.free.is_empty() {
                    strings::text(key!("props-join-misfit-none")).to_owned()
                } else {
                    m.free.iter().map(strings::render).collect::<Vec<_>>().join(", ")
                };
                self.notify(
                    strings::format(
                        key!("props-join-misfit"),
                        &[&m.tag, &free, &strings::render(&m.this)],
                    ),
                    false,
                );
            }
            if matches!(&row.value, RowValue::One { text: shown, .. } if shown.trim() == text.trim()) {
                self.property_grid.edit = None;
                self.property_grid.error = None;
                self.property_grid.tag_proposal = None;
                return Outcome::Done;
            }
        }
        if self
            .property_grid
            .choices
            .as_ref()
            .is_some_and(|c| c.kind == ChoiceKind::Options)
        {
            self.property_grid.choices = None;
        }
        let project = or_return!(crate::shell::gated(&self.project));
        // Frame of the lists reads a form as a list's Form row does, and refuses as it does.
        let (kind, path) = if row.key == crate::properties::LISTS_FRAME_ROW {
            ("report_block", "form")
        } else {
            (section.kind.as_str(), row.path.as_str())
        };
        let session = &project.session;
        let parsed = (session.typed_for(kind, path, &section.targets, &typed))
            .and_then(|text| session.parse_field_input(kind, path, &text));
        let parsed = match (parsed, choice) {
            (Ok(p), _) => p,
            (Err(InputError::Ambiguous { choices, .. }), Some(i)) => match choices.get(i) {
                Some((_, v)) => ParsedInput {
                    value: v.clone(),
                    notes: Vec::new(),
                },
                None => return failed(key!("error-bad-param"), &["choice"]),
            },
            (Err(InputError::Ambiguous { choices, .. }), None) => {
                self.property_grid.choices = Some(Choices {
                    row: key.to_owned(),
                    items: choices,
                    details: Vec::new(),
                    kind: ChoiceKind::Ambiguous,
                    index: None,
                });
                return Outcome::Done;
            }
            // The reason in the window's language.
            (Err(InputError::Invalid(why)), _) => return self.failed_under_row(key, why),
            (Err(InputError::UnknownPart(typed)), _) => {
                return self.failed_under_row(key, strings::keyed(key!("error-no-part"), vec![typed.into()]));
            }
            (Err(InputError::NotOneOf { typed, options }), _) => {
                let why = crate::properties::not_one_of_words(&section.kind, &row.path, &typed, &options);
                return self.failed_under_row(key, why);
            }
        };
        // A language object: the text replaces the one of the language the field opened on and the others stay; an
        // empty text removes that language, and with it the last one the value (the one rule, `compose_leaf`).
        let value = match self.mltext_object(&section, &row) {
            Some(object) => {
                let base = ew_api::output::table_edit::MemberBase {
                    language: self.source_language(&object),
                    value: Some(Value::Object(object)),
                };
                ew_api::output::table_edit::compose_leaf("", "", &base, &parsed.value, true)
                    .unwrap_or(parsed.value)
            }
            None => parsed.value,
        };
        let out = self.commit_value(key, value, text.to_owned(), parsed.notes);
        // A panel page's scale at which its layout runs over the frame says so, with Fit the layout to the sheet.
        if out == Outcome::Done
            && row.key == "page/scale"
            && let [page] = section.targets.as_slice()
            && let Some((now, fit)) = self.project_session().and_then(|s| s.layout_overruns(*page))
        {
            let said = strings::format(
                key!("toast-layout-overruns"),
                &[&now.to_string(), &fit.to_string()],
            );
            let fit = self.page_validity(*page, true).map(|v| {
                crate::notifications::Offer::steps(
                    "fit_sheet",
                    key!("action-layout-fit-sheet"),
                    v,
                    vec![("layout.fit_sheet", Value::Null)],
                )
            });
            self.notify_offer(said, fit);
        }
        out
    }

    /// Compiles the leaf `value` of row `key` into exactly one command and runs the commit path.
    pub(in crate::shell) fn commit_value(
        &mut self,
        key: &str,
        value: Value,
        typed: String,
        notes: Vec<String>,
    ) -> Outcome {
        let Some((section, row)) = self.props_find(key) else {
            return failed(key!("error-no-row"), &[key]);
        };
        // A frame row writes the title block.
        if let Some(out) = self.commit_frame_row(key, &value) {
            return out;
        }
        // Frame of the lists sets the Form of every list.
        if let Some(out) = self.commit_lists_frame(key, &value) {
            return out;
        }
        // A page's Connection grid changed while it holds items asks first, then fits them: every page, the
        // one on show or not, whatever it holds; `fields.set` would refuse it.
        if row.key == GRID_ROW
            && self.mode == crate::shell::Mode::Gui
            && let Some(page) = section.targets.first().copied()
            && let Some(word) = value
                .get("num")
                .and_then(Value::as_i64)
                .zip(value.get("den").and_then(Value::as_i64))
                .and_then(|(n, d)| crate::shell::creation::page_grid_word(n, d))
        {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            self.property_grid.choices = None;
            if let Some(out) = self.grid_question(page, word) {
                return out;
            }
        }
        // A bus device's PLC row gives it to the PLC chosen, or to a new one.
        if matches!(&row.route, crate::properties::EditRoute::Command { command } if command == "plc.add_to_plc")
        {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            let mut params = Map::new();
            if let Some(device) = section.targets.first() {
                params.insert("device".to_owned(), Value::String(device.to_string()));
            }
            // A choice is the PLC's ID; a name typed is the PLC of that name.
            if let Value::String(typed) = value {
                if typed.trim().is_empty() {
                    return Outcome::Done;
                }
                let plcs = self.plc_config_projects();
                let Some((config, _)) = plcs
                    .iter()
                    .find(|(id, name)| id.to_string() == typed || name.eq_ignore_ascii_case(typed.trim()))
                else {
                    let why = strings::keyed(key!("props-plc-unknown"), vec![typed.trim().into()]);
                    return self.failed_under_row(key, why);
                };
                params.insert("config".to_owned(), Value::String(config.to_string()));
            }
            return run_handler!(self, "plc.add_to_plc", &params);
        }
        // A page's Section row moves its pages to the end of the section chosen (doc 03 §6): its card first. A choice is
        // the section's number (empty: the front matter); a text typed is a choice's words or a number.
        if matches!(&row.route, crate::properties::EditRoute::Command { command }
            if command == <ew_api::commands::ReorderPages as ew_api::commands::Command>::NAME)
        {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            // Cleared: the front matter.
            let typed = match value {
                Value::String(typed) => typed,
                Value::Null => String::new(),
                _ => return Outcome::Done,
            };
            let choices = self
                .project
                .as_ref()
                .map(|p| super::page_section_choices(&p.session))
                .unwrap_or_default();
            let chosen = choices
                .iter()
                .find(|(text, v)| v.as_str() == Some(typed.trim()) || text.eq_ignore_ascii_case(typed.trim()))
                .map(|(_, v)| v.clone());
            let Some(chosen) = chosen else {
                let why = strings::keyed(key!("props-section-unknown"), vec![typed.trim().into()]);
                return self.failed_under_row(key, why);
            };
            // Only the pages that change section move: the section a page is in is no move (no card, no step).
            let chosen_number = chosen.as_str().unwrap_or_default().to_owned();
            let rows = self.page_rows();
            let pages: Vec<Value> = section
                .targets
                .iter()
                .filter_map(|t| rows.iter().find(|r| r.id == *t))
                .filter(|r| {
                    r.section.as_ref().map(|(n, _)| n.to_string()).unwrap_or_default() != chosen_number
                })
                .map(|r| Value::from(r.folio.clone()))
                .collect();
            if pages.is_empty() {
                return Outcome::Done;
            }
            let params = serde_json::json!({ "pages": pages, "section": chosen });
            let Value::Object(params) = params else {
                return Outcome::Done;
            };
            return run_handler!(self, "pages.reorder", &params);
        }
        // A layout row's choice or toggle is its text.
        if matches!(row.route, crate::properties::EditRoute::Command { .. }) {
            let text = match &value {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                Value::Null if matches!(row.ty, ew_api::output::FieldType::MlText) => "{}".to_owned(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            return self.commit_layout_row(&section, &row, &text);
        }
        let Some(member) = member_path(&row.route) else {
            return Outcome::refused(key!("reason-read-only"));
        };
        // The member's value on every target as the sheet shows it (the base of the edit).
        let member_key = format!("{}/{member}", section.key());
        let base = if member_key == row.key && !is_derived(&row) {
            match &row.value {
                RowValue::One { json, .. } => Some(json.clone()),
                _ => None,
            }
        } else {
            match self.props_find(&member_key).map(|(_, r)| r.value) {
                Some(RowValue::One { json, .. }) => Some(json),
                Some(RowValue::Varies { .. }) if row.path != member => {
                    return self.failed_under_row(key, key!("props-member-varies"));
                }
                _ => None,
            }
        };
        let Some(new) = compose_row(&section.kind, &member, &row.path, base.as_ref(), &value) else {
            return self.failed_under_row(key, key!("props-cannot-compose"));
        };
        // A value equal to the current one builds no command.
        let current = if row.path == member {
            match &row.value {
                RowValue::One { json, .. } if !is_derived(&row) => Some(json.clone()),
                RowValue::Absent if !is_derived(&row) => Some(Value::Null),
                _ => base.clone(),
            }
        } else {
            base.clone()
        };
        let unchanged = current.as_ref() == Some(&new) || (current.is_none() && new.is_null());
        // The Printed label row is the function text under another key, not an override.
        if unchanged && (!(is_derived(&row) && row.path == member) || row.key == PRINTED_LABEL_ROW) {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            self.property_grid.tag_proposal = None;
            return Outcome::Done;
        }
        let edit = self.pending_edit(&section, &row, &member, value, new, base, typed);
        self.property_grid.notes = notes.into_iter().map(strings::Kept::said).collect();
        self.run_edit(edit, false)
    }

    /// A layout row: one `Session::layout_edit` of the row's text, through the commit
    /// path of every edit (one preview, the policy, the commit); the text on show again builds no command unless it is a
    /// potential's that nobody typed, and a text that does not read stays under the row in words.
    fn commit_layout_row(
        &mut self,
        section: &crate::properties::SheetSection,
        row: &crate::properties::PropRow,
        text: &str,
    ) -> Outcome {
        let shown = match &row.value {
            RowValue::One { json, text } => Some(if crate::properties::is_cp_row(row) {
                json.get("designation")
                    .and_then(Value::as_str)
                    .map_or_else(|| text.clone(), str::to_owned)
            } else {
                text.clone()
            }),
            RowValue::Absent => Some(String::new()),
            RowValue::Varies { .. } => None,
        };
        // The shown text, or the row's value (a choice by ID), again builds no command.
        let same_value =
            matches!(&row.value, RowValue::One { json: Value::String(v), .. } if v == text.trim());
        if (shown.as_deref().map(str::trim) == Some(text.trim()) || same_value)
            && !confirms_potential(section, row, true)
        {
            self.property_grid.edit = None;
            self.property_grid.choices = None;
            self.property_grid.error = None;
            return Outcome::Done;
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(target) = section.targets.first().copied() else {
            return failed(key!("error-no-row"), &[&row.key]);
        };
        // A usual medium chosen: the ports the row defines its medium at, as for a medium of the project.
        let preset = text.strip_prefix(crate::shell::creation::PRESET_PREFIX);
        let edit = ew_api::output::LayoutEdit {
            kind: section.kind.clone(),
            target,
            others: section.targets.iter().skip(1).copied().collect(),
            row: row.path.clone(),
            text: preset.map_or_else(|| text.to_owned(), |_| ew_api::output::Uuid::nil().to_string()),
        };
        let cmd = match project.session.layout_edit(&edit) {
            Ok(c) => c,
            Err(ew_api::output::LayoutEditError::Refused(why)) => {
                return self.failed_under_row(row.key.clone(), why);
            }
            Err(e) => {
                let message = crate::shell::tools::layout_edit_words(&e);
                self.error_under_row(row.key.clone(), message.clone());
                return Outcome::Failed { message };
            }
        };
        // The usual medium is made and defined at those ports in one step (`fluid.medium.edit {set, at}`).
        // A define the reader refuses (a person's medium ID) goes on to the commit, which refuses it in words.
        let cmd = match (preset, cmd.parse::<DefineMedium>()) {
            (Some(word), Ok(Some(define))) => {
                let Some(set) = crate::shell::creation::medium_preset_set(word)
                    .and_then(|set| serde_json::from_value::<MediumParam>(set).ok())
                else {
                    return failed(key!("error-bad-param"), &["preset"]);
                };
                let first = ew_api::commands::HintCp {
                    function: define.function,
                    idx: define.idx,
                };
                let edit = EditMedium {
                    medium: None,
                    set: Some(set),
                    at: std::iter::once(first).chain(define.also).collect(),
                };
                match AnyCommand::of(&edit) {
                    Ok(made) => made,
                    Err(e) => return crate::shell::tools::command_failed(&e, &Value::Null),
                }
            }
            _ => cmd,
        };
        // Terminals that go to another strip: the one commit of Move to strip…, a refusal under the row.
        if cmd.name == MoveTerminals::NAME {
            let terminals = section.targets.clone();
            let out = self.commit_to_strip(&cmd, &terminals);
            self.property_grid.choices = None;
            match &out {
                Outcome::Done => {
                    self.property_grid.edit = None;
                    self.property_grid.error = None;
                }
                Outcome::Failed { message } => self.error_under_row(row.key.clone(), message.clone()),
                Outcome::Refused { .. } => {}
            }
            return out;
        }
        // A valve's position typed that another valve holds: the window offers to swap the two.
        if row.path == "derived.position"
            && let Ok(Some(attach)) = cmd.parse::<AttachChildren>()
            && let parent = attach.parent.as_uuid()
            && let Some(position) = attach.children.first().and_then(|c| c.position).map(u64::from)
            && let Some(holder) = project
                .session
                .valve_at(parent, position)
                .filter(|h| *h != target)
        {
            let tag = |d| project.session.device_tag(d).unwrap_or_default();
            let text = strings::format(
                key!("toast-position-held"),
                &[&position.to_string(), &tag(parent), &tag(holder)],
            );
            self.property_grid.edit = None;
            self.property_grid.error = None;
            let swap = self.session_validity().map(|v| {
                crate::notifications::Offer::new(
                    "swap",
                    strings::text(key!("action-fluid-swap")).to_owned(),
                    v,
                    crate::notifications::Run::Swap {
                        device: target,
                        holder,
                    },
                )
            });
            self.notify_offer(text, swap);
            return Outcome::Done;
        }
        // A new layout view gets its legend page (doc 12 §5.4).
        let new_view = row.path.ends_with("surface") && matches!(row.value, RowValue::Absent);
        // A placement moved or turned by its rows says the ways it leaves no longer holding, as the arrows say them.
        let moved = [MovePlacement::NAME, CentreThings::NAME]
            .contains(&cmd.name.as_str())
            .then(|| self.panel_tables()?.placement(target).map(|p| p.tag.clone()))
            .flatten();
        let stale_before = self.stale_ways();
        // A position typed for a placement on a rail goes to the nearest place that fits: what it became is said.
        let typed = (row.path == "derived.position")
            .then(|| {
                let Ok(Some(moved)) = cmd.parse::<MovePlacement>() else {
                    return None;
                };
                let s = moved.pose.t[0].0;
                let panel = self.panel_tables()?;
                let before = panel.placement(target)?.clone();
                before.carrier?;
                Some((panel, before, i128::from(s)))
            })
            .flatten();
        let pending = PendingEdit {
            row: row.key.clone(),
            kind: section.kind.clone(),
            targets: section.targets.iter().map(ToString::to_string).collect(),
            route: row.route.clone(),
            path: row.path.clone(),
            leaf: None,
            base: None,
            command: cmd,
            typed: text.to_owned(),
            label: crate::properties::row_label_text(section, row),
        };
        let out = self.run_edit(pending, false);
        if out == Outcome::Done && new_view {
            self.add_view_legend();
        }
        if out == Outcome::Done
            && let Some(tag) = moved
        {
            let said = strings::format(key!("toast-layout-moved"), &[&tag]);
            self.say_stale_ways(stale_before, Some(said));
        }
        if out == Outcome::Done
            && let Some((panel, before, s)) = typed
            && let Some(said) = self.typed_position_said(&panel, &before, s)
        {
            self.notify(said, true);
        }
        out
    }

    /// The Group row of terminals: one `StripEdit::GroupLabel` over the section's terminals, through
    /// the commit path of every edit (one preview, the policy, the commit or the card); the same text builds no command.
    fn commit_group_label(
        &mut self,
        section: &crate::properties::SheetSection,
        row: &crate::properties::PropRow,
        text: &str,
    ) -> Outcome {
        let label = text.trim().to_owned();
        let current = match &row.value {
            RowValue::One { text, .. } => Some(text.clone()),
            RowValue::Absent => Some(String::new()),
            RowValue::Varies { .. } => None,
        };
        if current.as_deref() == Some(label.as_str()) {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            return Outcome::Done;
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let edit = ew_api::output::StripEdit::GroupLabel {
            terminals: section.targets.clone(),
            label: label.clone(),
        };
        let cmd = match project.session.strip_edit(&edit) {
            Ok(c) => c,
            Err(ew_api::output::StripEditError::Refused(reason_key)) => {
                return Outcome::Refused {
                    reason: Key::run_time(reason_key).into(),
                };
            }
            Err(e) => {
                let message = message_of(&Err(e));
                self.error_under_row(row.key.clone(), message.clone());
                return Outcome::Failed { message };
            }
        };
        let pending = PendingEdit {
            row: row.key.clone(),
            kind: section.kind.clone(),
            targets: section.targets.iter().map(ToString::to_string).collect(),
            route: row.route.clone(),
            path: row.path.clone(),
            leaf: None,
            base: None,
            command: cmd,
            typed: text.to_owned(),
            label: crate::properties::row_label_text(section, row),
        };
        self.run_edit(pending, false)
    }

    /// The command of an edit.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pending_edit(
        &self,
        section: &SheetSection,
        row: &PropRow,
        member: &str,
        leaf: Value,
        new: Value,
        base: Option<Value>,
        typed: String,
    ) -> PendingEdit {
        let targets: Vec<String> = section.targets.iter().map(ToString::to_string).collect();
        let (name, params) = match &row.route {
            crate::properties::EditRoute::SettingsMember { member: m } => (
                SetProjectSettings::NAME.to_owned(),
                json!({ "member": m, "value": new }),
            ),
            crate::properties::EditRoute::SupplyMember { path } => (
                SetProjectSettings::NAME.to_owned(),
                json!({ "member": format!("supply.{path}"), "value": new }),
            ),
            crate::properties::EditRoute::FieldsSet { kind, path } => {
                let mut params = json!({ "kind": kind, "targets": targets, "path": path, "value": new });
                // A part a library holds and the project does not (a tube part, a part use's part): embedded with the
                // edit.
                let copies = new
                    .get("copy")
                    .or_else(|| leaf.get("copy"))
                    .and_then(Value::as_str)
                    .and_then(|c| c.parse().ok())
                    .zip(self.project.as_ref())
                    .map(|(c, p)| p.session.module_part_copies(c))
                    .unwrap_or_default();
                if !copies.is_empty() {
                    params["copies"] = Value::Array(copies);
                }
                (SetFields::NAME.to_owned(), params)
            }
            crate::properties::EditRoute::Command { .. } | crate::properties::EditRoute::ReadOnly(_) => {
                (String::new(), Value::Null)
            }
        };
        // A module's start typed as the profile's text or a keyword goes through
        // `plc.set_start`, which reads it with the module's profile.
        let start_dir = match row.path.as_str() {
            "plc_module.start.input" => Some("input"),
            "plc_module.start.output" => Some("output"),
            _ => None,
        };
        let (name, params) = match (section.kind.as_str(), start_dir, &leaf) {
            ("device", Some(dir), Value::String(spec)) => (
                SetStart::NAME.to_owned(),
                json!({ "modules": targets, "dir": dir, "spec": spec }),
            ),
            _ => (name, params),
        };
        PendingEdit {
            row: row.key.clone(),
            kind: section.kind.clone(),
            targets,
            route: row.route.clone(),
            path: row.path.clone(),
            leaf: (row.path != member).then_some(leaf),
            base,
            command: AnyCommand { name, params },
            typed,
            label: crate::properties::row_label_text(section, row),
        }
    }

    /// The commit path of an edit: the exposure guard, one preview, the policy, then the commit or the card.
    /// `card` forces the card (a rebuilt stale card).
    pub(super) fn run_edit(&mut self, edit: PendingEdit, card: bool) -> Outcome {
        self.property_grid.tag_proposal = None;
        let row = edit.row.clone();
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(meta) = project.session.command_meta(&edit.command.name) else {
            return failed(key!("error-unknown-action"), &[&edit.command.name]);
        };
        if meta.exposure != Exposure::Edit {
            return Outcome::refused(key!("reason-human-only"));
        }
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        let submit = self.tool_submit();
        let frame: &mut Frame = self;
        let calls = &frame.calls;
        let Some(project) = &mut frame.project else {
            return Outcome::Done;
        };
        bump(calls, |c| c.preview_with += 1);
        let result = project.session.preview_with(&edit.command, submit);
        let derived = match &result {
            Ok(p) => project.session.derived_diff(p),
            Err(_) => Default::default(),
        };
        let changes = result.as_ref().map_or(0, |p| p.diff().len());
        // The edited row or its settable member is an outgoing identifier (`plc_module.start.input` is below
        // `plc_module.start`).
        let member_key = member_path(&edit.route).map(|m| format!("{}/{m}", edit.kind));
        let identifier = self.props_find(&row).is_some_and(|(_, r)| r.identifier)
            || member_key
                .and_then(|k| self.props_find(&k))
                .is_some_and(|(_, r)| r.identifier);
        let targets = edit.targets.len().max(1);
        // The edit's whole effect is the field itself: its records, no derived text and nothing the command says besides.
        let alone = changes <= targets
            && derived.is_empty()
            && result.as_ref().is_ok_and(|p| p.outcome().notices.is_empty());
        let decision = policy(
            targets,
            identifier,
            derived.tags.len(),
            meta.cost,
            alone,
            result.is_ok(),
        );
        let section = self.props_find(&row).map(|(s, _)| s);
        match (decision, result) {
            (Decision::Error, Err(e)) => {
                let refusal = self.refusal(&e, section.as_ref());
                // Under the row by key where the refusal is one, so that it follows a switch of the language.
                let mut why = refusal.text();
                let mut message = refusal.words(&edit.command.params);
                // A proposal says what the person can do instead: the "Use …" button under the row.
                if let Some(proposal) = self.tag_proposal_for(&edit) {
                    why = why.map(|t| {
                        strings::keyed(
                            key!("props-tag-proposal"),
                            vec![ew_api::TextArg::Text(t), proposal.tag.clone().into()],
                        )
                    });
                    message = strings::format(key!("props-tag-proposal"), &[&message, &proposal.tag]);
                    self.property_grid.tag_proposal = Some(proposal);
                }
                match why {
                    Some(why) => self.error_under_row(row, why),
                    None => self.error_under_row(row, message.clone()),
                }
                self.property_grid.card = None;
                Outcome::Failed { message }
            }
            (Decision::Direct, Ok(preview)) if !card => {
                self.property_grid.card = None;
                let state = PreviewState {
                    base_rev: rev,
                    command: edit.command.params.clone(),
                    name: edit.command.name.clone(),
                    result: Ok(preview),
                    derived,
                };
                self.commit_edit(state, &edit)
            }
            (decision, result) => {
                let reason = match decision {
                    Decision::Card(r) => r,
                    _ => key!("reason-rebuilt"),
                };
                self.property_grid.card = Some(Card {
                    preview: PreviewState {
                        base_rev: rev,
                        command: edit.command.params.clone(),
                        name: edit.command.name.clone(),
                        result: result.map_err(|e| self.refusal(&e, section.as_ref())),
                        derived,
                    },
                    targets: edit.targets.len(),
                    changes,
                    reason,
                    edit,
                    origin: CardOrigin::Properties(PropertiesCardOrigin::Properties),
                    page_delete: None,
                });
                self.property_grid.edit = None;
                self.property_grid.error = None;
                self.property_grid.tag_proposal = None;
                Outcome::Done
            }
        }
    }

    /// Commits a kept, fresh preview of `edit` (`Whole::commit`); a commit with several targets shows the
    /// toast.
    pub(super) fn commit_edit(&mut self, state: PreviewState, edit: &PendingEdit) -> Outcome {
        let section = self.props_find(&edit.row).map(|(s, _)| s);
        // The workshop's Rail fixing or Duct fixing changed: the toast says how many holes followed.
        let fixings = (edit.path.contains("rail_fixing") || edit.path.contains("duct_fixing"))
            .then(|| self.project_session().map(ew_api::Session::carrier_fixing_holes))
            .flatten();
        // Things of one face are counted by their own words ("4 devices, 3 cable glands"), as the sheet's title counts
        // them, not by the record kind of the first of them.
        let things = (self.property_grid.sheet())
            .filter(|s| s.header.thing.is_some())
            .map(|s| s.header.title.clone());
        let looks = (edit.kind == "potential_def").then(|| self.wire_looks());
        let outcome = self.commit(&edit.command, Kept::Card(state, section.as_ref()));
        match &outcome {
            Outcome::Done => {
                self.property_grid.edit = None;
                self.property_grid.error = None;
                self.property_grid.tag_proposal = None;
                self.property_grid.choices = None;
                self.property_grid.popup = None;
                // The toast: the count of a change of several records, then what the command did beside the row (its
                // outcome's notices, which a card lists before Apply), each a sentence of its own, with Undo.
                let mut sentences: Vec<String> = Vec::new();
                if edit.targets.len() > 1 {
                    // Sentence case, as the table's toast; the sentence starts with a capital where a language puts the
                    // label first.
                    let label = strings::in_sentence(&strings::render(&edit.label));
                    let sentence = match &things {
                        Some(words) => {
                            strings::format(key!("toast-set-things"), &[&label, &strings::in_sentence(words)])
                        }
                        None => strings::format(
                            key!("toast-set"),
                            &[
                                &label,
                                &edit.targets.len().to_string(),
                                &kind_plural(&edit.kind, edit.targets.len()),
                            ],
                        ),
                    };
                    sentences.push(strings::sentence_start(&sentence).into_owned());
                }
                sentences.extend(self.notice_sentences());
                sentences.extend(looks.and_then(|before| {
                    let potentials: Vec<_> = edit.targets.iter().filter_map(|t| t.parse().ok()).collect();
                    self.wires_changed(&before, &potentials)
                }));
                // The pressure of a medium several supplies give: whose circuits changed, and New medium for the supply
                // on show, which takes the pressure typed for itself alone.
                let shared = self.shared_pressure(&edit.command);
                let own = section
                    .as_ref()
                    .and_then(|s| s.rows.iter().find(|r| r.key == edit.row)?.link.as_ref())
                    .and_then(|l| l.actions.first())
                    .filter(|(action, _)| !shared.is_empty() && *action == "fluid.medium_own")
                    .cloned();
                let own = own.and_then(|step| {
                    let device = step.1["device"].as_str()?.parse().ok()?;
                    let tag = self.project_session()?.device_tag(device)?;
                    let valid = self.committed_undo_validity()?;
                    self.property_grid.pressure_typed = Some(valid.clone());
                    let label = strings::format(key!("note-action-medium-own"), &[&tag]);
                    let offer = crate::notifications::Offer::steps(
                        "new_medium",
                        key!("note-action-medium-own"),
                        valid,
                        vec![step],
                    );
                    Some(offer.once().labelled(label))
                });
                sentences.extend(shared);
                if let Some(before) = fixings
                    && let Some(after) = self.project_session().map(ew_api::Session::carrier_fixing_holes)
                {
                    sentences.push(strings::format_counted(
                        crate::count_key!("toast-fixings-followed"),
                        after,
                        &[&before.to_string()],
                    ));
                }
                if !sentences.is_empty() {
                    let undo = self.undo_offer();
                    self.notes
                        .push(crate::notifications::Note::of("edit", sentences).offering([undo, own]));
                }
            }
            Outcome::Failed { message } => {
                self.error_under_row(edit.row.clone(), message.clone());
            }
            Outcome::Refused { .. } => {}
        }
        outcome
    }

    /// The proposal of a refused single-device tag-letter edit (FR-NUM-029: refused with the next free counter
    /// proposed, never replaced silently): the letter with the counter cleared, which online numbering (FR-NUM-007)
    /// fills with the next free one in the same transaction. The proposal is structural, never read from the
    /// refusal's text: its preview must succeed and change the device's printed tag; the tag comes from that preview's
    /// derived tag change and the counter from the device's `tag.counter` in the preview's after-state. `None` for several targets, another field, a proposal whose preview
    /// fails, or one that changes no tag (a refusal the cleared counter does not cure).
    fn tag_proposal_for(&mut self, edit: &PendingEdit) -> Option<crate::properties::TagProposal> {
        if edit.kind != "device" || edit.path != "tag.letter" || edit.targets.len() != 1 {
            return None;
        }
        let base_rev = self.revision()?;
        let Ok(Some(set)) = edit.command.parse::<SetFields>() else {
            return None;
        };
        let letter = match set.path.as_str() {
            "tag.letter" => set.value,
            "tag" => set.value.get("letter")?.clone(),
            _ => return None,
        };
        let target = &edit.targets[0];
        let device = |path: &str, value: Value| SetFields {
            kind: KindName::Device,
            targets: set.targets.clone(),
            path: path.to_owned(),
            value,
            copies: Vec::new(),
        };
        let cmd = AnyCommand::of(&SetManyFields {
            edits: vec![device("tag.counter", Value::Null), device("tag.letter", letter)],
            copies: Vec::new(),
        })
        .ok()?;
        let submit = self.tool_submit();
        let project = self.project.as_mut()?;
        let preview = project.session.preview_with(&cmd, submit).ok()?;
        let change = project
            .session
            .derived_diff(&preview)
            .tags
            .into_iter()
            .find(|t| t.key.to_string() == *target)
            .filter(|t| t.after != t.before)?;
        // The counter online numbering gave, read from the device in the preview's after-state: never from the printed
        // tag's trailing digits, which also hold the page in the strip format `{letter}{page}{counter}` (`-X1031`) and a
        // parent's digits in a child tag.
        let after = project.session.query_over(preview.candidate());
        let counter = after.devices().get(change.key)?.tag.counter?.to_string();
        Some(crate::properties::TagProposal {
            row: edit.row.clone(),
            tag: change.after,
            counter,
            command: cmd,
            base_rev,
        })
    }

    /// `text` typed into one device's Tag field names another device the device's one
    /// representation can join (`Session::join_proposal`): the rename is refused and the error line proposes the join,
    /// accepted by `props.accept_tag_proposal` ("Join -K1"). `None` otherwise (the field's other behaviour).
    fn propose_join(&mut self, section: &SheetSection, key: &str, text: &str) -> Option<Outcome> {
        let [device] = section.targets.as_slice() else {
            return None;
        };
        let base_rev = self.revision()?;
        let proposal = self.project.as_ref()?.session.join_proposal(*device, text)?;
        let join = AnyCommand::of(&JoinDevice {
            rep: Id::from_uuid(proposal.rep),
            device: Id::from_uuid(proposal.device),
        })
        .ok()?;
        // A free function of the device the symbol becomes is named ("-201Q1 has an undrawn solenoid 14: make this symbol
        // that?"); else the symbol joins as an auxiliary contact.
        let shown = match &proposal.slot {
            Some(slot) => strings::keyed(
                key!("props-join-slot-proposal"),
                vec![proposal.tag.clone().into(), slot.clone().into()],
            ),
            None => strings::keyed(key!("props-join-proposal"), vec![proposal.tag.clone().into()]),
        };
        // The message says what the person can do: the "Join …" button under the row.
        self.property_grid.choices = None;
        let out = self.failed_under_row(key, shown);
        self.property_grid.tag_proposal = Some(crate::properties::TagProposal {
            row: key.to_owned(),
            tag: proposal.tag,
            counter: String::new(),
            command: join,
            base_rev,
        });
        Some(out)
    }

    /// `props.accept_tag_proposal` (the "Use -102F2" button under a refused tag-letter edit): commits the proposal
    /// in one undo step; the tag stays unfrozen and the toast names the new tag and its counter.
    pub(crate) fn act_props_accept_tag_proposal(&mut self) -> Outcome {
        let Some(proposal) = self.property_grid.tag_proposal.take() else {
            return Outcome::refused(key!("reason-no-tag-proposal"));
        };
        // A proposal is accepted only while its refusal is on show and the project has not changed since (a stale
        // proposal would set another device's or another state's tag).
        let on_show = self
            .property_grid
            .error
            .as_ref()
            .is_some_and(|(r, _)| *r == proposal.row);
        if !on_show || self.revision() != Some(proposal.base_rev) {
            return Outcome::refused(key!("reason-no-tag-proposal"));
        }
        let section = self.props_find(&proposal.row).map(|(s, _)| s);
        let (outcome, notices) = self.run_logged_or_commit(&proposal.command, section.as_ref());
        if outcome == Outcome::Done {
            self.property_grid.edit = None;
            self.property_grid.error = None;
            self.property_grid.tag_proposal = None;
            let toast = if let Ok(Some(join)) = proposal.command.parse::<JoinDevice>() {
                self.joined_toast(join.rep.as_uuid(), &notices)
            } else {
                Some(strings::format(
                    key!("toast-tag-proposal"),
                    &[&proposal.tag, &proposal.counter],
                ))
            };
            if let Some(toast) = toast {
                self.notify(toast, true);
            }
            // The proposal takes the place of the text it was made for, in the field of Properties or of a device row's
            // F2, which it closes.
            let renamed = self.rename.take_if(|r| r.tag);
            let targets = section.map(|s| s.targets).unwrap_or_default();
            self.forget_typed(|f| match f {
                Field::Property { of, row } => *of == targets && *row == proposal.row,
                Field::RowName { kind, row } => {
                    (renamed.as_ref()).is_some_and(|r| r.kind == *kind && r.key == *row)
                }
                _ => false,
            });
        }
        outcome
    }

    /// Shows the sheet of `device` in the grid (the pane opened when it is closed, the device the selection), so
    /// that a navigator's F2 on a device row edits the tag through the Tag field's own path. The tag on show, or `None`
    /// when the sheet has no editable Tag row.
    pub(in crate::shell) fn tag_rename_sheet(&mut self, device: ew_api::output::Uuid) -> Option<String> {
        if !self
            .panes
            .layout
            .panes()
            .contains(&crate::layout::PaneKind::Properties)
        {
            let _ = self.act_props_show(&Map::new());
        }
        let items = vec![EntityRef(device)];
        if self.tools.selection.items != items {
            let _ = self
                .tools
                .selection
                .apply(&crate::tools::SelectionChange::Replace(items));
        }
        self.sync_properties();
        let (section, row) = self.props_find(TAG_ROW)?;
        if section.targets != [device] || self.props_refusal(&section, &row, RowAction::Edit).is_some() {
            return None;
        }
        match row.value {
            RowValue::One { text, .. } => Some(text),
            _ => Some(String::new()),
        }
    }

    /// Commits `text` typed for the tag of `device` (a navigator's F2 on a device row) through the grid's own
    /// rows: a tag another device prints and the device can join goes to the Tag row (its "Join -K1" proposal); a text
    /// that changes only the letter or only the counter of the tag on show goes to the Letter or the Counter row
    /// (FR-NUM-029: a counter collision on the page is refused, a letter edit with the next free counter proposed);
    /// any other text goes to the Tag row (the typed tag frozen). The refusal and the proposal stay in the grid's state
    /// ([`Self::nav_rename_error`] shows them under the inline field).
    pub(in crate::shell) fn tag_rename_commit(
        &mut self,
        device: ew_api::output::Uuid,
        text: &str,
    ) -> Outcome {
        let Some(shown) = self.tag_rename_sheet(device) else {
            return Outcome::refused(key!("reason-nav-not-renamable"));
        };
        // A terminal's tag is its strip and its number, never a letter and a counter of its own.
        let terminal = (self.props_find(TAG_ROW))
            .is_some_and(|(_, r)| matches!(r.route, crate::properties::EditRoute::Command { .. }));
        let row_text = |s: &Self, key: &str| match s.props_find(key).map(|(_, r)| r.value) {
            Some(RowValue::One { text, .. }) => text,
            _ => String::new(),
        };
        let letter = row_text(self, "device/tag.letter");
        let counter = row_text(self, "device/tag.counter");
        let joins = self
            .project
            .as_ref()
            .is_some_and(|p| p.session.join_proposal(device, text).is_some());
        let (row, value) = match tag_edit_of(&shown, &letter, &counter, text) {
            Some((row, value)) if !joins && !terminal => (row, value),
            _ => (TAG_ROW, text.to_owned()),
        };
        let p = json!({"row": row, "value": value});
        match p {
            Value::Object(m) => self.act_props_set(&m),
            _ => Outcome::Done,
        }
    }

    /// The refusal under a device row's F2 field (the grid's error line of the tag's rows) and its proposal.
    pub fn nav_rename_error(&self) -> Option<(String, Option<&crate::properties::TagProposal>)> {
        self.rename.as_ref().filter(|r| r.tag)?;
        let (row, message) = self.property_grid.error()?;
        if !matches!(row, TAG_ROW | "device/tag.letter" | "device/tag.counter") {
            return None;
        }
        let proposal = self.property_grid.tag_proposal().filter(|p| p.row == row);
        Some((message, proposal))
    }

    /// What the last commit's command did beside what was asked (its outcome's notices, which a card lists before
    /// Apply), each a sentence of its own: the toast's lines after a direct commit.
    pub(in crate::shell) fn notice_sentences(&self) -> Vec<String> {
        (self.tools.commit_notices.iter())
            .map(|n| strings::sentence(n))
            .collect()
    }

    /// The toast after `rep` joined a device: "Joined -K1 (NO contact 13-14) at 102-C4", then what the removed
    /// source device carried (`notices`); `None` for a representation that draws no function of a device.
    pub(in crate::shell) fn joined_toast(
        &self,
        rep: ew_api::output::Uuid,
        notices: &[String],
    ) -> Option<String> {
        let j = self.project.as_ref()?.session.joined_text(rep)?;
        // The function's kind in the window's language.
        let kind = strings::render(&j.kind);
        let text = strings::format(key!("toast-joined"), &[&j.tag, &kind, &j.place]);
        Some(if notices.is_empty() {
            text
        } else {
            strings::format(
                key!("toast-joined-dropped"),
                &[strings::without_stop(&text), &ew_l10n::listed(notices)],
            )
        })
    }

    /// One command through the grid's commit path: a fresh preview, then `Whole::commit`; with the
    /// notices of the command's outcome (what it dropped instead of refusing), read on its preview.
    pub(in crate::shell) fn run_logged_or_commit(
        &mut self,
        cmd: &dyn DynCommand,
        section: Option<&SheetSection>,
    ) -> (Outcome, Vec<String>) {
        let Some(rev) = self.revision() else {
            return (Outcome::Done, Vec::new());
        };
        if !self.is_writable() {
            return (Outcome::refused(key!("reason-read-only")), Vec::new());
        }
        let command = match crate::shell::tools::kept_of(cmd) {
            Ok(command) => command,
            Err(e) => return (crate::shell::tools::command_failed(&e, &Value::Null), Vec::new()),
        };
        let submit = self.tool_submit();
        let Some(project) = &mut self.project else {
            return (Outcome::Done, Vec::new());
        };
        let result = project.session.preview_with(cmd, submit);
        let derived = match &result {
            Ok(p) => project.session.derived_diff(p),
            Err(_) => Default::default(),
        };
        let state = PreviewState {
            base_rev: rev,
            command: command.params.clone(),
            name: command.name.clone(),
            result: result.map_err(|e| self.refusal(&e, section)),
            derived,
        };
        let notices = match &state.result {
            Ok(p) => crate::shell::tools::notices_words(&p.outcome().notices),
            Err(refusal) => {
                return (
                    Outcome::Failed {
                        message: refusal.words(&state.command),
                    },
                    Vec::new(),
                );
            }
        };
        (self.commit(&command, Kept::Card(state, section)), notices)
    }

    /// Whether a choice editor's list is open under an empty field with nothing highlighted in it: Enter there has
    /// nothing to take.
    fn nothing_chosen(&self) -> bool {
        let grid = &self.property_grid;
        grid.choices
            .as_ref()
            .is_some_and(|c| c.kind == ChoiceKind::Options && c.index.is_none() && !c.items.is_empty())
            && grid
                .edit
                .as_ref()
                .is_some_and(|e| e.buffer.trim().is_empty() && e.initial.as_deref().unwrap_or("").is_empty())
    }

    /// `props.choose`: `index` of the choices under a field (an ambiguous reading, the multi-language switch, a choice
    /// editor's options) or of the row's actions popup commits it; `step` (±1) moves the choices' highlight (Up,
    /// Down); with neither the highlighted choice is committed, else the buffer (Enter in a choice editor), but an
    /// empty field whose list nothing is highlighted in keeps its list and says that nothing is chosen.
    pub(crate) fn act_props_choose(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(step) = p.get("step") {
            let Some(step) = step.as_i64() else {
                return failed(key!("error-bad-param"), &["step"]);
            };
            let Some(c) = &mut self.property_grid.choices else {
                return Outcome::refused(key!("reason-no-choices"));
            };
            if c.items.is_empty() {
                return Outcome::Done;
            }
            let last = c.items.len() as i64 - 1;
            let at = match c.index {
                None if step > 0 => 0,
                None => last,
                Some(i) => (i as i64 + step).clamp(0, last),
            };
            c.index = Some(at as usize);
            return Outcome::Done;
        }
        let index = match p.get("index") {
            Some(v) => match v.as_u64().and_then(|i| usize::try_from(i).ok()) {
                Some(i) => i,
                None => return failed(key!("error-bad-param"), &["index"]),
            },
            None => match self.property_grid.choices.as_ref().and_then(|c| c.index) {
                Some(i) => i,
                // Enter in an empty choice editor whose list nothing is highlighted in: the list stays open and says
                // so, where committing the empty field would close it and set nothing, silently.
                None if self.nothing_chosen() => return Outcome::refused(key!("reason-nothing-chosen")),
                None if self.property_grid.edit.is_some() => {
                    return self
                        .act_props_commit(&Map::from_iter([("confirm".to_owned(), Value::Bool(true))]));
                }
                None => return failed(key!("error-missing-param"), &["index"]),
            },
        };
        if let Some(Popup::Actions { row, .. }) = self.property_grid.popup.clone() {
            if self.props_find(&row).is_none() {
                return failed(key!("error-no-row"), &[&row]);
            }
            let Some(item) = self.row_menu(&row).get(index).copied() else {
                return failed(key!("error-bad-param"), &["index"]);
            };
            self.property_grid.popup = None;
            return match item {
                RowMenuItem::Action(action) => self.row_action(&row, action),
                RowMenuItem::MakeVariable => {
                    let mut params = Map::new();
                    params.insert("row".to_owned(), Value::String(row));
                    run_handler!(self, "props.make_variable", &params)
                }
                // The Parts row's Choose part… (the device's own part, wherever its use stands), Add part… and Edit
                // part….
                RowMenuItem::ChoosePart { .. } => run_handler!(self, "part.choose", &Map::new()),
                RowMenuItem::ReplacePart { index } => {
                    let mut params = Map::new();
                    params.insert("use".to_owned(), json!(index));
                    run_handler!(self, "part.choose", &params)
                }
                RowMenuItem::AddPart => {
                    let mut params = Map::new();
                    params.insert("add".to_owned(), Value::Bool(true));
                    run_handler!(self, "part.choose", &params)
                }
                RowMenuItem::RemovePart { index } => self.remove_part_use(index),
                RowMenuItem::EditPart => run_handler!(self, "parts.open", &Map::new()),
                RowMenuItem::Placeholder => run_handler!(self, "part.placeholder", &Map::new()),
                RowMenuItem::GoToSource => self.props_go_to_source(&row),
                RowMenuItem::CpUnused { on } => {
                    let point = match self.props_find(&row).map(|(_, r)| r.value) {
                        Some(RowValue::One { json, .. }) => json,
                        _ => return failed(key!("error-no-row"), &[&row]),
                    };
                    let mut params = Map::new();
                    params.insert("function".to_owned(), point["function"].clone());
                    params.insert("idx".to_owned(), point["idx"].clone());
                    params.insert("on".to_owned(), Value::Bool(on));
                    self.act_cp_unused(&params)
                }
                RowMenuItem::ChoosePlug | RowMenuItem::OpenPort => {
                    let found = self.props_find(&row);
                    let Some(closed) = found.as_ref().and_then(|(_, r)| super::rows::closed_port(r)) else {
                        return failed(key!("error-no-row"), &[&row]);
                    };
                    if item == RowMenuItem::ChoosePlug {
                        let port = format!(
                            "{}:{}",
                            closed["function"].as_str().unwrap_or_default(),
                            closed["idx"]
                        );
                        let params = Map::from_iter([("port".to_owned(), Value::String(port))]);
                        run_handler!(self, "part.choose", &params)
                    } else {
                        let open = json!({ "function": closed["function"], "idx": closed["idx"] });
                        self.dispatch("command.run", &json!({ "cmd": ClosePort::NAME, "params": open }))
                    }
                }
                RowMenuItem::FunctionOverPath => self.dispatch("text.function_over_path", &Value::Null),
                RowMenuItem::BridgeTerminals => self.dispatch("strip.bridge", &Value::Null),
                RowMenuItem::TakeOutOfBridge => self.dispatch("strip.unbridge", &Value::Null),
                RowMenuItem::RenumberWires => self.dispatch("wires.renumber", &Value::Null),
                RowMenuItem::RenumberPages => {
                    let page = self
                        .props_find(&row)
                        .and_then(|(s, _)| s.targets.first().copied());
                    let params = page.map_or(Value::Null, |p| {
                        let page = crate::canvas::PageId(ew_dl::Destination::Page(p));
                        json!({ "section": self.section_text_of(page) })
                    });
                    self.dispatch("pages.renumber", &params)
                }
                RowMenuItem::Link { .. } => self.follow_row_link(&row),
                RowMenuItem::Sensor {
                    action,
                    sensor,
                    label,
                } => self.run_sensor_entry(action, sensor, label),
                RowMenuItem::NextFreeAddress => {
                    let port = self
                        .props_find(&row)
                        .and_then(|(s, _)| s.targets.first().copied());
                    let value = port
                        .and_then(|p| self.project.as_ref()?.session.next_free_address(p))
                        .map(|address| json!(address));
                    match value {
                        Some(value) => self.commit_value(&row, value, String::new(), Vec::new()),
                        None => Outcome::refused(key!("reason-no-free-address")),
                    }
                }
                RowMenuItem::RenameField | RowMenuItem::RemoveField => {
                    let mut params = Map::new();
                    let key = crate::shell::properties::own_fields::own_key(&row).unwrap_or_default();
                    params.insert("key".to_owned(), Value::String(key.to_owned()));
                    if item == RowMenuItem::RenameField {
                        self.act_field_rename(&params)
                    } else {
                        self.act_field_remove(&params)
                    }
                }
            };
        }
        let Some(choices) = self.property_grid.choices.take() else {
            return Outcome::refused(key!("reason-no-choices"));
        };
        let Some((_, value)) = choices.items.get(index).cloned() else {
            self.property_grid.choices = Some(choices);
            return failed(key!("error-bad-param"), &["index"]);
        };
        // New medium… opens its form; the medium it makes is set on the row's tubes.
        if value.is_null()
            && self.props_find(&choices.row).is_some_and(|(_, r)| {
                matches!(&r.route, crate::properties::EditRoute::Command { command } if command == DefineMedium::NAME)
            })
        {
            self.property_grid.edit = None;
            let out = run_handler!(self, "fluid.medium_new", &Map::new());
            self.property_grid.medium_for = Some(choices.row.clone());
            return out;
        }
        // A form that needs a member of a person's own: its word and a space go into the editor, which stays open.
        if let Value::String(started) = &value
            && started.ends_with(' ')
            && self
                .props_find(&choices.row)
                .is_some_and(|(_, r)| matches!(r.ty.inner(), crate::properties::FieldType::Variant(_)))
        {
            if let Some(edit) = self.property_grid.edit.as_mut() {
                edit.buffer.clone_from(started);
            }
            self.hold_row_text(choices.row.clone(), started);
            return Outcome::Done;
        }
        let typed = self
            .property_grid
            .edit
            .as_ref()
            .map_or_else(String::new, |e| e.buffer.clone());
        match choices.kind {
            ChoiceKind::Ambiguous | ChoiceKind::MlTextSwitch | ChoiceKind::Options => {
                self.commit_value(&choices.row, value, typed, Vec::new())
            }
        }
    }
}
