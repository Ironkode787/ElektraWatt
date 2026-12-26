// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property grid in the shell: the sheet fetched once per key, the row
//! cursor, the edit buffer, the commit path, the card, the toast and `select.set`.
//!
//! **The sheet** is fetched at the end of a dispatch when the pane is in the layout and its key (project session,
//! revision, the records) changed: a selection change, a focused-page change with an empty selection, or a new
//! revision makes exactly one `Session::property_sheet` call; row moves, topic toggles, typing, choices and popups
//! make none. With the pane closed there is no sheet and no call.
//!
//! **The commit path**: an edit compiles into exactly one command (`fields.set` or `project.settings.set`),
//! refused unless its exposure is `Edit`. It is previewed once (`Session::preview_with`); the edit policy decides
//! on the preview: a direct edit commits the kept preview (the window: `Session::commit`; headless: a one-line command
//! log through `Session::run_script`, as `command.run`), any other shows the card. A stale card is never re-previewed
//! with its old parameters: Apply checks the edited member against the base value and refuses
//! `reason-changed-meanwhile` when it moved, else rebuilds the edit on the current values and shows a fresh card.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_api::output::Uuid;
use ew_api::{AnyCommand, CmdError};
use ew_dl::{Destination, EntityRef};
use serde_json::{Map, Value};

use super::State;
use crate::key;
use crate::navigators::NavKind;
use crate::properties::{
    Block, Place, PropRow, PropertiesState, PropertySheet, RowAction, RowValue, SheetKey, SheetSection,
    TopicLine, VisibleRow, face_of, find_row, is_advanced, is_derived, lay_out, lay_out_open, place_of,
    rows_on_show,
};
use crate::shell::CardOrigin;
use crate::shell::navigation::{Focus, bump};
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::PreviewRefusal;

mod edit;

mod commit;

mod rows;

/// The key of a terminal's Group row and of its Printed label row.
const GROUP_ROW: &str = "device/derived.group";
/// A panel page's Surface view row: its choices are the surfaces by ID.
const SURFACE_ROW: &str = "page/derived.surface";
const PRINTED_LABEL_ROW: &str = "device/derived.printed_label";
/// The key of a device's Tag row.
const TAG_ROW: &str = "device/derived.tag";
// A page's Connection grid row, a choice of the grids New page offers, in their words.

/// The choices of the Connection grid row: each grid of `PAGE_GRIDS` in its words, with its value.
fn grid_choices() -> Vec<(String, Value)> {
    crate::shell::creation::PAGE_GRIDS
        .iter()
        .filter_map(|w| {
            Some((
                strings::choice_text(w),
                crate::shell::creation::page_grid_value(w)?,
            ))
        })
        .collect()
}

/// The choices of a page's and a report block's Form row: the project's forms, each by its name in the window's
/// language (doc 09 §3.8).
fn form_choices(session: &ew_api::Session) -> Vec<(ew_api::output::Uuid, String)> {
    session
        .frame_forms()
        .iter()
        .map(|(id, name)| (*id, crate::shell::text_words(name)))
        .collect()
}

/// The choices of a page's Section row (doc 03 §6): the front matter (the value empty), then the sections by number,
/// each "4 – Control" (its number alone without a title), the value its number.
fn page_section_choices(session: &ew_api::Session) -> Vec<(String, serde_json::Value)> {
    let q = session.query();
    let mut sections: Vec<(u16, String)> = q
        .sections()
        .iter()
        .map(|(_, s)| {
            (
                s.number,
                s.title.neutral_or_first().unwrap_or_default().trim().to_owned(),
            )
        })
        .collect();
    sections.sort();
    std::iter::once((
        strings::text(key!("nav-front-matter")).to_owned(),
        serde_json::Value::from(""),
    ))
    .chain(sections.into_iter().map(|(n, title)| {
        let text = if title.is_empty() {
            n.to_string()
        } else {
            strings::format(key!("section-choice"), &[&n.to_string(), &title])
        };
        (text, serde_json::Value::from(n.to_string()))
    }))
    .collect()
}

/// The grid row and value of a tag typed for a device whose tag on show is `shown` (letter `letter`, counter
/// `counter`) when the typed text changes exactly one of the two and keeps the rest: `-102F1` → `-102K1` is the Letter
/// row with `K`, `-X1031` → `-X1032` the Counter row with `2` (the strip format `{letter}{page}{counter}`). `None` for
/// any other text (the same tag, both changed, another prefix), which the Tag row takes.
fn tag_edit_of(shown: &str, letter: &str, counter: &str, typed: &str) -> Option<(&'static str, String)> {
    if letter.is_empty() || counter.is_empty() {
        return None;
    }
    let head = shown.strip_suffix(counter)?;
    let at = head.rfind(letter)?;
    let (before, after) = (&head[..at], &head[at + letter.len()..]);
    let rest = typed.trim().strip_prefix(before)?;
    let typed_letter: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
    let typed_counter = rest[typed_letter.len()..].strip_prefix(after)?;
    if typed_letter.is_empty()
        || typed_counter.is_empty()
        || !typed_counter.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    match (typed_letter != letter, typed_counter != counter) {
        (true, false) => Some(("device/tag.letter", typed_letter)),
        (false, true) => Some(("device/tag.counter", typed_counter.to_owned())),
        _ => None,
    }
}

/// Why the editable row `row` does not offer `action`, in its own words: Edit on a heading, a list, a map or a value no
/// words read; Clear on a value that is not set or that its record needs; Override on a value that is not derived; Reset
/// on one without an override; Freeze on a value that is no derived identifier or is frozen; Unfreeze on one that is not.
fn not_offered(row: &PropRow, action: RowAction) -> Key<'static> {
    use crate::properties::FieldType;
    match action {
        RowAction::Edit => match row.ty.inner() {
            // A group, and a tagged value whose forms hold members, stand as a heading over their member rows.
            FieldType::Group(_) | FieldType::Variant(_) => key!("reason-edit-heading"),
            FieldType::List(_) => key!("reason-edit-list"),
            FieldType::Map(_) => key!("reason-edit-map"),
            _ => key!("reason-edit-no-words"),
        },
        RowAction::Clear if matches!(row.value, RowValue::Absent) => key!("reason-clear-unset"),
        RowAction::Clear => key!("reason-clear-needed"),
        RowAction::Override => key!("reason-override-not-derived"),
        RowAction::Reset => key!("reason-reset-no-override"),
        RowAction::Freeze => key!("reason-freeze-not-identifier"),
        RowAction::Unfreeze => key!("reason-unfreeze-not-frozen"),
    }
}

/// The sentence of a strip edit's refusal (the Group row's error line).
fn message_of(result: &Result<AnyCommand, ew_api::output::StripEditError>) -> String {
    match result {
        Err(ew_api::output::StripEditError::Invalid(m)) => crate::shell::tools::rejected_words(m),
        Err(ew_api::output::StripEditError::Refused(k)) => strings::text(Key::run_time(k)).to_owned(),
        Err(ew_api::output::StripEditError::Ambiguous(c)) => c
            .iter()
            .map(|x| strings::render(&x.text))
            .collect::<Vec<_>>()
            .join("; "),
        Err(ew_api::output::StripEditError::Command(e)) => {
            crate::shell::tools::command_error_message(e, &Value::Null)
        }
        Ok(_) => String::new(),
    }
}

impl Area<State> {
    /// A command refusal as the grid shows it ([`PreviewRefusal::on_records`]) with the target named by its label (the
    /// header's title for one target, else the title of that record's own sheet: one `Session::property_sheet` call,
    /// on a refusal only), page IDs as folios and other IDs left out.
    pub(in crate::shell) fn refusal(&self, e: &CmdError, section: Option<&SheetSection>) -> PreviewRefusal {
        let rows = self.page_rows();
        // A target's own words, else "target 2", worded when the refusal is shown.
        let label = |i: usize| -> ew_api::Text {
            let target = section.and_then(|s| s.targets.get(i).copied());
            let single = section.is_some_and(|s| s.targets.len() == 1);
            match (target, &self.project) {
                (Some(_), _) if single => ew_api::Text::bare(
                    self.property_grid
                        .sheet()
                        .map_or(String::new(), |s| s.header.title.clone()),
                ),
                (Some(t), Some(p)) => {
                    bump(&self.calls, |c| c.property_sheet += 1);
                    ew_api::Text::bare(p.session.property_sheet(&[t]).header.title)
                }
                _ => strings::keyed(
                    key!("props-target-n"),
                    vec![ew_api::TextArg::Plain((i + 1).to_string())],
                ),
            }
        };
        // A parameter path `/targets/<i>` names the target by its label ("on -101F1: …").
        let on = match e {
            CmdError::InvalidParams { path, .. } => path
                .strip_prefix("/targets/")
                .and_then(|i| i.parse::<usize>().ok())
                .map(label),
            _ => None,
        };
        PreviewRefusal::on_records(e.clone(), on, &|u| {
            rows.iter()
                .find(|r| r.id.to_string() == u)
                .map(|r| r.folio.clone())
        })
    }

    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The property grid's state.
    pub fn property_grid(&self) -> &PropertiesState {
        &self.property_grid
    }

    /// The form a bus port's field takes, said under its editor: for `bus_port.address`
    /// the address form of the port's bus with an example (`Session::bus_address_form`), for `bus_port.termination`
    /// its words; `None` for another field or a function without a bus port.
    fn port_field_hint(&self, function: ew_api::output::Uuid, field: &str) -> Option<String> {
        match field {
            "bus_port.address" => {
                let key = self.project_session()?.bus_address_form(function)?;
                Some(strings::text(Key::run_time(key)).to_owned())
            }
            "bus_port.termination" => Some(strings::text(key!("hint-termination")).to_owned()),
            _ => None,
        }
    }

    /// What the open Properties editor says under it: the form of a bus port's address or termination (one port
    /// selected); `None` for another row.
    pub fn property_edit_hint(&self) -> Option<String> {
        let edit = self.property_grid.edit()?;
        let (section, row) = crate::properties::find_row(self.property_grid.sheet()?, &edit.row)?;
        match section.targets.as_slice() {
            [function] if section.kind == "function" => self.port_field_hint(*function, &row.path),
            _ => None,
        }
    }

    /// What the edited cell of navigator `kind`'s table says under it: in the Bus table the form of the port's
    /// Address or Termination, then, with more than one row marked, that Ctrl+Enter sets them all
    /// (`navigators::table::commit_all_hint`), a line each; `None` when neither applies.
    pub fn table_edit_hint(&self, kind: NavKind) -> Option<String> {
        let nav = self.nav(kind)?;
        let form = (kind == NavKind::Bus)
            .then(|| {
                let edit = nav.table_mode()?.edit()?;
                let field = match edit.column.as_str() {
                    "address" => "bus_port.address",
                    "termination" => "bus_port.termination",
                    _ => return None,
                };
                let (_, node) = nav.node_of(&edit.row)?;
                self.port_field_hint(*node.records.first()?, field)
            })
            .flatten();
        let all = crate::navigators::table::commit_all_hint(nav);
        match (form, all) {
            (Some(f), Some(a)) => Some(format!("{f}\n{a}")),
            (f, a) => f.or(a),
        }
    }

    /// Whether the property pane is in the layout of the project view.
    pub fn properties_shown(&self) -> bool {
        self.has_project()
            && self.wizard().is_none()
            && self.first_run().is_none()
            && self
                .layout()
                .panes()
                .contains(&crate::layout::PaneKind::Properties)
    }

    /// The Properties topics a person opened or closed against their faces' defaults (`[properties] toggled`).
    pub fn properties_toggled(&self) -> BTreeSet<String> {
        self.settings.properties_toggled.iter().cloned().collect()
    }

    /// The sheet on show laid out by its face ([`lay_out`]): Key rows, topics, More, Advanced while it is on, the
    /// filter in force; empty without a sheet.
    pub fn properties_layout(&self) -> Vec<Block<'_>> {
        let Some(sheet) = self.property_grid.sheet() else {
            return Vec::new();
        };
        lay_out(
            sheet,
            face_of(sheet),
            &self.properties_toggled(),
            self.settings.properties_show_advanced,
            self.properties_filter(),
        )
    }

    /// The sheet on show laid out with every topic open and no filter ([`lay_out_open`]): every row it can show, the
    /// Advanced rows while they are on. What the label column is decided over; empty without a sheet.
    pub fn properties_layout_open(&self) -> Vec<Block<'_>> {
        let Some(sheet) = self.property_grid.sheet() else {
            return Vec::new();
        };
        lay_out_open(sheet, self.settings.properties_show_advanced)
    }

    /// The rows on show, top to bottom: what the row cursor moves through.
    pub fn properties_rows(&self) -> Vec<VisibleRow<'_>> {
        rows_on_show(&self.properties_layout())
    }

    /// The topics of the sheet on show, whatever the filter hides.
    fn properties_topics(&self) -> Vec<TopicLine> {
        let Some(sheet) = self.property_grid.sheet() else {
            return Vec::new();
        };
        lay_out(sheet, face_of(sheet), &self.properties_toggled(), false, "")
            .into_iter()
            .filter_map(|b| match b {
                Block::Topic(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    /// Opens or closes `topic` in the settings, where its key is stored while it differs from its face's default;
    /// whether that changed them.
    fn set_topic_open(&mut self, topic: &TopicLine, open: bool) -> bool {
        if topic.open == open {
            return false;
        }
        let stored = &mut self.settings.properties_toggled;
        match stored.iter().position(|k| *k == topic.key) {
            Some(i) => {
                stored.remove(i);
            }
            None => {
                stored.push(topic.key.clone());
                stored.sort();
            }
        }
        true
    }

    /// Whether the grid shows the Advanced rows (`[properties] show_advanced`; `props.show_advanced`).
    pub fn properties_show_advanced(&self) -> bool {
        self.settings.properties_show_advanced
    }

    /// `props.show_advanced {on?}`: shows or hides the Advanced rows (else it toggles), remembered in the settings file.
    pub(crate) fn act_props_show_advanced(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = match p.get("on") {
            None => !self.settings.properties_show_advanced,
            Some(v) => match v.as_bool() {
                Some(b) => b,
                None => return failed(key!("error-bad-param"), &["on"]),
            },
        };
        if on != self.settings.properties_show_advanced {
            self.settings.properties_show_advanced = on;
            self.save_settings();
        }
        Outcome::Done
    }

    /// The filter in force: the text of the header's filter field.
    pub fn properties_filter(&self) -> &str {
        self.property_grid.filter.trim()
    }

    /// `props.filter {text}`: sets the text of the header's filter field; the rows on show are those whose label or
    /// value contains it, case-folded, in every topic, a closed one too.
    pub(crate) fn act_props_filter(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "text") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
            Ok(Some(t)) => t.to_owned(),
        };
        self.property_grid.filter = text;
        self.property_grid.popup = None;
        Outcome::Done
    }

    /// The focused row: the row the cursor was moved to while it is on show, else the first row on show.
    pub fn properties_row(&self) -> Option<String> {
        let rows = self.properties_rows();
        if let Some(moved) = self.property_grid.moved_row()
            && rows.iter().any(|r| r.row.key == moved)
        {
            return Some(moved.to_owned());
        }
        rows.first().map(|r| r.row.key.clone())
    }

    /// The records the sheet is for: the project in `props.project` mode, else the selection made on the page on show or
    /// standing on it, else the focused page, else (no page on show) the project. A page change leaves the selection in the shell (it survives tabs and pages), but the pane
    /// shows its own sheet again until the selection is made on the new page (window check, item 6).
    fn sheet_ids(&self) -> Vec<EntityRef> {
        let Some(p) = &self.project else {
            return Vec::new();
        };
        let generation = self.tools.selection.generation;
        if self.property_grid.project_mode == Some((generation, self.current_page())) {
            return vec![EntityRef(p.session.query().project().id.as_uuid())];
        }
        let made_here = self
            .property_grid
            .selection_page
            .as_ref()
            .is_some_and(|(g, page)| *g == generation && *page == self.current_page());
        // A selection the page on show counts (the HUD's and the status bar's count, [`Whole::canvas_selected`]) is
        // shown however it came there: moved to it (Move to page, Move to a new page, the PLC card's Move to page) or
        // selected again after it was made on another page. One resolver, so the count and the pane never disagree.
        // A potential lies on no page: it stays shown on each.
        if !self.tools.selection.is_empty()
            && (made_here || self.canvas_selected() > 0 || self.potential_picked().is_some())
        {
            return self.tools.selection.items.clone();
        }
        match self.current_page().map(|id| id.0) {
            Some(Destination::Page(u)) => vec![EntityRef(u)],
            // No page on show: the project's sheet, not an empty pane (doc 16 §6.1).
            _ => vec![EntityRef(p.session.query().project().id.as_uuid())],
        }
    }

    /// Whether the sheet on show is that of the records `of` and has the row `row`: a text typed for another selection's
    /// row is not given to this one's.
    pub(in crate::shell) fn shows_row_of(&self, of: &[ew_api::output::Uuid], row: &str) -> bool {
        self.sheet_records() == of && self.props_find(row).is_some()
    }

    /// The records the sheet on show is of.
    pub fn sheet_records(&self) -> Vec<ew_api::output::Uuid> {
        let key = self.property_grid.key.as_ref();
        key.map_or_else(Vec::new, |k| k.ids.iter().map(|id| id.0).collect())
    }

    /// Fetches the sheet when the pane is shown and its key changed (the end of every dispatch, a layout change).
    pub(in crate::shell) fn sync_properties(&mut self) {
        // The page a selection was made on: a page change with nothing selected there shows the page's own sheet
        // (window check, item 6).
        let generation = self.tools.selection.generation;
        if self
            .property_grid
            .selection_page
            .as_ref()
            .is_none_or(|(g, _)| *g != generation)
        {
            self.property_grid.selection_page = Some((generation, self.current_page()));
        }
        if !self.properties_shown() {
            self.property_grid.sheet = None;
            self.property_grid.key = None;
            return;
        }
        let (Some(epoch), Some(rev)) = (self.project_epoch(), self.revision()) else {
            return;
        };
        let ids = self.sheet_ids();
        let decks = if ids == self.tools.selection.items {
            self.tools.selection.decks.clone()
        } else {
            BTreeMap::new()
        };
        let key = SheetKey {
            epoch,
            rev,
            ids,
            decks,
            language: strings::generation(),
            frame: self.frame_choice().cloned(),
        };
        if self.property_grid.key.as_ref() == Some(&key) {
            return;
        }
        let same_records = self
            .property_grid
            .key
            .as_ref()
            .is_some_and(|k| k.epoch == key.epoch && k.ids == key.ids && k.decks == key.decks);
        // Another language with the same records: what the sheet had open in words (a choice list, a popup, the notes
        // under rows) goes with them, and the edit and the card stay, which the row's key, its path and the typed text
        // identify. The error under a row stays: a text by key is worded in the new language, words made in the old one
        // are not shown (`strings::Kept`).
        if same_records
            && self
                .property_grid
                .key
                .as_ref()
                .is_some_and(|k| k.language != key.language)
        {
            self.property_grid.choices = None;
            self.property_grid.popup = None;
            self.property_grid.notes.clear();
        }
        if !same_records {
            // Another selection: an open edit, its choices, a popup and the card go; the row cursor follows.
            self.property_grid.edit = None;
            self.property_grid.error = None;
            self.property_grid.tag_proposal = None;
            self.property_grid.choices = None;
            self.property_grid.popup = None;
            // The grid's card goes, and says so; a replace card is the find pane's and does not follow the selection.
            if let Some(card) = self
                .property_grid
                .card
                .take_if(|c| matches!(c.origin, CardOrigin::Properties(_)))
            {
                let text = strings::format(key!("toast-preview-left"), &[&card.command()]);
                self.notify(text, false);
            }
            self.property_grid.row = None;
            self.property_grid.notes.clear();
        }
        let kinds = |s: &PropertySheet| s.sections.iter().map(|x| x.kind.clone()).collect::<Vec<_>>();
        let before = self.property_grid.sheet.as_deref().map(kinds);
        let sheet = match key.frame.as_ref().and_then(|c| self.frame_sheet(c)) {
            Some(frame) => frame,
            None => self.fetch_sheet_decks(&key.ids, &key.decks),
        };
        // A filter typed for one kind of thing does not hide the rows of another ("grid" typed on a page hid a
        // breaker's rows): it clears when the selection changes kind.
        if !same_records && before.is_some_and(|b| b != kinds(&sheet)) {
            self.property_grid.filter.clear();
        }
        self.property_grid.sheet = Some(Arc::new(sheet));
        self.property_grid.key = Some(key);
    }

    /// One `Session::property_sheet` call, counted, with the shell's read-only reason.
    pub(in crate::shell) fn fetch_sheet(&self, ids: &[EntityRef]) -> PropertySheet {
        self.fetch_sheet_decks(ids, &BTreeMap::new())
    }

    /// [`Self::fetch_sheet`] with explicit terminal row levels `decks` from the selection.
    fn fetch_sheet_decks(&self, ids: &[EntityRef], decks: &BTreeMap<Uuid, BTreeSet<u8>>) -> PropertySheet {
        let Some(p) = &self.project else {
            return PropertySheet {
                rev: 0,
                header: Default::default(),
                sections: Vec::new(),
                missing: 0,
                read_only: None,
                languages: Vec::new(),
            };
        };
        bump(&self.calls, |c| c.property_sheet += 1);
        let uuids: Vec<_> = ids.iter().map(|e| e.0).collect();
        let mut sheet = p.session.property_sheet_decks(&uuids, decks);
        sheet.read_only = self.read_only_reason().map(str::to_owned);
        crate::properties::grid_in_words(&mut sheet, strings::LengthOf::Project(p.session.decimal_comma()));
        crate::properties::style_in_words(&mut sheet);
        crate::properties::ends_in_words(&mut sheet, |id| p.session.selection_words(id));
        crate::properties::report_columns_in_words(&mut sheet, |id| {
            p.session.report_column_words(id, strings::rule_language())
        });
        crate::properties::forms_in_words(
            &mut sheet,
            || form_choices(&p.session),
            |page| p.session.page_default_frame(page),
        );
        crate::properties::enums_in_words(&mut sheet);
        crate::properties::command_choices_in_words(&mut sheet);
        crate::properties::surfaces_in_words(&mut sheet, &uuids, |id| {
            p.session
                .layout_words(id.parse().ok()?)
                .map(|w| strings::render(&w))
        });
        crate::properties::words_in_language(&mut sheet);
        crate::properties::report_source_in_words(&mut sheet);
        self.wire_numbers_in_row(&mut sheet);
        crate::properties::values_in_words(&mut sheet);
        crate::properties::shapes_in_words(
            &mut sheet,
            &|ty, value| p.session.field_value_words(ty, value),
            &|id, kind, path| p.session.stored_field_json(kind, id, path),
        );
        self.made_from_in_words(&mut sheet);
        crate::shell::title_block_paths::people_in_rows(&mut sheet);
        self.own_fields_in_rows(&mut sheet);
        if sheet.sections.iter().any(|s| s.kind == "project") {
            self.lists_frame_in_row(&mut sheet, &form_choices(&p.session));
        }
        // The Part function row's kind in the window's language: each target's words, by the English its text prints.
        for section in &mut sheet.sections {
            let kinds: Vec<(String, String)> = (section.targets.iter())
                .filter_map(|id| p.session.part_function_words(*id))
                .map(|t| (t.english(), strings::render(&t)))
                .collect();
            let words = |t: &mut String| {
                if let Some((_, w)) = kinds.iter().find(|(english, _)| english == t) {
                    *t = w.clone();
                }
            };
            for row in section.rows.iter_mut().filter(|r| r.path == "template_entry") {
                match &mut row.value {
                    RowValue::One { text, .. } => words(text),
                    RowValue::Varies { texts, .. } => texts.iter_mut().for_each(&words),
                    RowValue::Absent => {}
                }
            }
        }
        crate::properties::cps_in_words(&mut sheet);
        crate::properties::solenoids_in_words(&mut sheet);
        crate::properties::ports_in_words(&mut sheet);
        crate::properties::connection_kind_in_words(&mut sheet);
        Self::positions_in_words(&mut sheet, &p.session);
        Self::valve_positions_in_words(&mut sheet, &p.session);
        crate::properties::header_in_words(&mut sheet);
        // The header's finding chips in the UI language, as the Messages detail renders
        // them, for the online report's finding of the chip's rule and message.
        let lang = strings::rule_language();
        if lang != ew_l10n::render::DEFAULT_LANGUAGE && !sheet.header.findings.is_empty() {
            let report = p
                .session
                .check(p.session.online_scheme(), ew_api::checks::CheckMode::Online);
            for chip in &mut sheet.header.findings {
                if let Some(f) = report
                    .findings
                    .iter()
                    .find(|f| f.rule == chip.rule && f.message() == chip.message)
                {
                    chip.message = ew_api::checks::messages::render(f, lang);
                }
            }
        }
        // A read-only project's rows offer nothing.
        if sheet.read_only.is_some() {
            for s in &mut sheet.sections {
                for r in &mut s.rows {
                    r.actions.clear();
                }
            }
        }
        sheet
    }

    /// The project's Made from template row by the template's name in the list (a dash must not stand for a
    /// project made from a template), else in words that it is no template of the list; the ID and the generation the
    /// project records under it say nothing to a person and are left out.
    fn made_from_in_words(&self, sheet: &mut PropertySheet) {
        for section in sheet.sections.iter_mut().filter(|s| s.kind == "project") {
            let Some(row) = section.rows.iter_mut().find(|r| r.path == "basic_project") else {
                continue;
            };
            let RowValue::One { json, text } = &mut row.value else {
                continue;
            };
            let Some(id) = json.get("id").and_then(Value::as_str).map(str::to_owned) else {
                continue;
            };
            *text = self
                .settings
                .templates
                .iter()
                .find(|t| {
                    ew_api::template_summary(std::path::Path::new(&t.dir))
                        .is_ok_and(|s| s.id.to_string() == id)
                })
                .map_or_else(
                    || strings::text(key!("props-template-not-listed")).to_owned(),
                    |t| t.name.clone(),
                );
            row.ty = crate::properties::FieldType::Text;
            section.rows.retain(|r| !r.path.starts_with("basic_project."));
        }
    }

    /// A representation's position reads in millimetres after the place the head and every list give its symbol
    /// (`102-C5 · x 18.5 y 74.1 mm`), never in nanometres; one decimal, as the status bar's, with the project's
    /// decimal separator (`comma`).
    fn positions_in_words(sheet: &mut PropertySheet, session: &ew_api::Session) {
        let comma = session.decimal_comma();
        for section in sheet.sections.iter_mut().filter(|s| s.kind == "representation") {
            let place = section.targets.first().and_then(|r| session.symbol_place(*r));
            for row in section.rows.iter_mut().filter(|r| r.key == "representation/pos") {
                let RowValue::One { json, text } = &mut row.value else {
                    continue;
                };
                let Some([x, y]) = json
                    .as_array()
                    .and_then(|a| Some([a.first()?.as_i64()?, a.get(1)?.as_i64()?]))
                else {
                    continue;
                };
                let mm =
                    |nm: i64| strings::mm_number(&crate::canvas::mm1(nm), strings::LengthOf::Project(comma));
                let (x_mm, y_mm) = (mm(x), mm(y));
                *text = match &place {
                    Some(place) => strings::format(key!("props-position-cell"), &[place, &x_mm, &y_mm]),
                    None => strings::format(key!("props-position"), &[&x_mm, &y_mm]),
                };
            }
        }
    }

    /// A valve terminal's Valve positions row in the window's words: `1 -K1-Q1 · 2 blanking plate · 3 empty`, a phrase a
    /// position, so the grid wraps it at its words as prose (doc 16a §6.8).
    fn valve_positions_in_words(sheet: &mut PropertySheet, session: &ew_api::Session) {
        for section in sheet.sections.iter_mut().filter(|s| s.kind == "device") {
            let Some(terminal) = section.targets.first().copied() else {
                continue;
            };
            for row in section
                .rows
                .iter_mut()
                .filter(|r| r.key == "device/derived.valve_positions")
            {
                if let RowValue::One { text, .. } = &mut row.value {
                    let phrases: Vec<String> = session
                        .terminal_positions(terminal)
                        .iter()
                        .map(|(n, p)| format!("{n} {}", crate::area::rack_position_text(p)))
                        .collect();
                    *text = phrases.join(PropRow::BETWEEN_WORDS);
                    row.words = phrases.into_iter().map(ew_api::Text::bare).collect();
                }
            }
        }
    }

    /// The row named by `row` in `p`, else the focused row. A terminal's function text is its Printed label row, which
    /// a script made before the two were one row names by the function text's key.
    pub(in crate::shell) fn props_row_param(&self, p: &Map<String, Value>) -> Result<String, Outcome> {
        match string_param(p, "row")? {
            Some(r) => {
                let sheet = self
                    .property_grid
                    .sheet()
                    .ok_or(Outcome::refused(key!("reason-no-sheet")))?;
                if r == "device/function_text"
                    && find_row(sheet, r).is_none()
                    && find_row(sheet, PRINTED_LABEL_ROW).is_some()
                {
                    return Ok(PRINTED_LABEL_ROW.to_owned());
                }
                if find_row(sheet, r).is_none() {
                    return Err(failed(key!("error-no-row"), &[r]));
                }
                Ok(r.to_owned())
            }
            None => self
                .properties_row()
                .ok_or(Outcome::refused(key!("reason-no-row"))),
        }
    }

    /// The section and row of `key` in the current sheet, cloned.
    pub(in crate::shell) fn props_find(&self, key: &str) -> Option<(SheetSection, PropRow)> {
        let sheet = self.property_grid.sheet()?;
        find_row(sheet, key).map(|(s, r)| (s.clone(), r.clone()))
    }

    /// Why a row cannot take `action` now, as the outcome that refuses it: `None` when it can. A read-only
    /// project refuses with `reason-read-only`; in an editable project a derived row is computed
    /// (`reason-row-computed`), a human-only row keeps `reason-human-only`, a row with another read-only reason reads
    /// that reason in a sentence (`crate::properties::refusal_text`, a formatted refusal), and an editable
    /// row that does not offer the action says why it does not ([`not_offered`]).
    fn props_refusal(&self, section: &SheetSection, row: &PropRow, action: RowAction) -> Option<Outcome> {
        let sheet = self.property_grid.sheet()?;
        let refused = |reason_key: Key<'static>| {
            Some(Outcome::Refused {
                reason: reason_key.into(),
            })
        };
        if sheet.read_only.is_some() || !self.is_writable() {
            return refused(key!("reason-read-only"));
        }
        if row.actions.contains(&action) {
            return None;
        }
        if crate::properties::of_library(row) {
            return refused(key!("reason-row-library"));
        }
        if is_derived(row) {
            return refused(key!("reason-row-computed"));
        }
        match crate::properties::refusal_text(sheet, section, row) {
            Some(_)
                if matches!(
                    row.route,
                    crate::properties::EditRoute::ReadOnly(
                        crate::properties::FieldReadOnly::HumanOnly { .. }
                    )
                ) =>
            {
                refused(key!("reason-human-only"))
            }
            Some(message) => Some(Outcome::Failed { message }),
            None => refused(not_offered(row, action)),
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // View actions

    /// `props.show` (View ▸ Properties): toggles the pane, or sets it with `on`.
    pub(crate) fn act_props_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let shown = self
            .panes
            .layout
            .panes()
            .contains(&crate::layout::PaneKind::Properties);
        let want = p.get("on").and_then(Value::as_bool).unwrap_or(!shown);
        if want != shown {
            let layout = if want {
                self.panes.layout.with_properties()
            } else {
                self.panes.layout.without(crate::layout::PaneKind::Properties)
            };
            self.replace_layout(layout);
            if !want && self.focus == Some(Focus::Properties) {
                self.focus = self.area.as_ref().map(|a| Focus::Canvas(a.focused));
            }
        }
        Outcome::Done
    }

    /// `props.focus` (E, Alt+Enter on the canvas): the pane gets the focus (shown first when closed, its column brought
    /// back when it is collapsed to its rail: the keys follow only a pane on show, doc 16 §4.4).
    pub(crate) fn act_props_focus(&mut self) -> Outcome {
        use crate::layout::PaneKind;
        if !self.panes.layout.panes().contains(&PaneKind::Properties) {
            let _ = self.act_props_show(&Map::new());
        }
        if !self
            .panes
            .layout
            .shown_panes(self.chrome.rail_collapsed)
            .contains(&PaneKind::Properties)
        {
            self.chrome.rail_collapsed = false;
        }
        self.focus = Some(Focus::Properties);
        Outcome::Done
    }

    /// `props.project` (Project properties): the project record until the selection changes, `select.set` sets it
    /// (`{"ids": []}` too), or another page shows; the page's own rows show again then.
    pub(crate) fn act_props_project(&mut self) -> Outcome {
        self.property_grid.project_mode = Some((self.tools.selection.generation, self.current_page()));
        self.act_props_focus()
    }

    /// `select.set`: `ids` (UUID texts) or `refs` (command-log references); an empty list clears; one unresolvable
    /// entry refuses the whole action with the resolver's message.
    pub(crate) fn act_select_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        let mut items: Vec<EntityRef> = Vec::new();
        match (p.get("ids"), p.get("refs")) {
            (Some(Value::Array(ids)), None) => {
                for v in ids {
                    let Some(text) = v.as_str() else {
                        return failed(key!("error-bad-param"), &["ids"]);
                    };
                    match project.session.resolve_reference(&format!("id:{text}")) {
                        Ok(u) => items.push(EntityRef(u)),
                        // A potential no definition names is picked by a connection point of it, no record.
                        Err(why) => match text.parse().ok().filter(|u| project.session.is_potential(*u)) {
                            Some(u) => items.push(EntityRef(u)),
                            None => {
                                return Outcome::Failed {
                                    message: crate::shell::tools::rejected_words(&why),
                                };
                            }
                        },
                    }
                }
            }
            (None, Some(Value::Array(refs))) => {
                for v in refs {
                    let Some(text) = v.as_str() else {
                        return failed(key!("error-bad-param"), &["refs"]);
                    };
                    if let Some(ends) = text.strip_prefix("wire:") {
                        match self.wire_of_page(ends) {
                            Ok(e) => items.push(e),
                            Err(out) => return out,
                        }
                        continue;
                    }
                    match project.session.resolve_reference(text) {
                        Ok(u) => items.push(EntityRef(u)),
                        Err(why) => {
                            return Outcome::Failed {
                                message: crate::shell::tools::rejected_words(&why),
                            };
                        }
                    }
                }
            }
            (None, None) => return failed(key!("error-missing-param"), &["ids"]),
            _ => return failed(key!("error-bad-param"), &["ids"]),
        }
        let change = crate::tools::SelectionChange::Replace(items);
        if self.tools.selection.apply(&change) {
            self.announce_selection();
        }
        // A selection set, even the empty one it was, ends the project's sheet (`props.project`).
        self.property_grid.project_mode = None;
        Outcome::Done
    }

    /// `edit.select_all` (Ctrl+A on the canvas, doc 16 §4.6): every object the page shown draws, as a rubber band
    /// around the whole page would take them.
    pub(crate) fn act_select_all(&mut self) -> Outcome {
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let entities = &c.page().entities;
        // In the band's reading order, so that a replay lists them as the window did.
        let items = match entities.iter().map(|(_, r)| *r).reduce(|a, b| a.union(b)) {
            Some(all) => crate::tools::band_selection(entities, all, true),
            None => Vec::new(),
        };
        if self
            .tools
            .selection
            .apply(&crate::tools::SelectionChange::Replace(items))
        {
            self.announce_selection();
        }
        Outcome::Done
    }

    /// The drawn connection of the page shown whose ends the page text names `<a> -> <b>` (either way round; quotes
    /// around an end are optional): a wire whose drawn route another wire or a symbol's body covers
    /// cannot be clicked, so `select.set` takes `wire:<a> -> <b>` beside the session's references. No such wire, or
    /// several, fail with a message.
    fn wire_of_page(&self, ends: &str) -> Result<EntityRef, Outcome> {
        let unquote = |s: &str| s.trim().trim_matches('"').to_owned();
        let Some((a, b)) = ends.split_once("->").map(|(a, b)| (unquote(a), unquote(b))) else {
            return Err(failed(key!("error-wire-reference"), &[ends]));
        };
        let Some(c) = self.canvas() else {
            return Err(Outcome::refused(key!("reason-no-page")));
        };
        let hits: Vec<EntityRef> = crate::describe::page_wires(c.page())
            .into_iter()
            .filter(|(_, x, y)| (*x == a && *y == b) || (*x == b && *y == a))
            .map(|(e, _, _)| e)
            .collect();
        match hits.as_slice() {
            [one] => Ok(*one),
            [] => Err(failed(key!("error-wire-reference"), &[ends])),
            _ => Err(failed(key!("error-wire-ambiguous"), &[ends])),
        }
    }

    /// Ensures `key` is visible on the sheet by opening its closed topic (and turning Advanced on when
    /// `open_advanced` is true and the row is advanced).
    pub(in crate::shell) fn ensure_row_visible(&mut self, key: &str, open_advanced: bool) {
        let Some(sheet) = self.property_grid.sheet.clone() else {
            return;
        };
        let Some((_, row)) = find_row(&sheet, key) else {
            return;
        };
        if open_advanced && !self.settings.properties_show_advanced && is_advanced(row) {
            self.settings.properties_show_advanced = true;
            self.save_settings();
        }
        let Some(Place::Topic(topic)) = place_of(&sheet, key) else {
            return;
        };
        if let Some(line) = self.properties_topics().into_iter().find(|t| t.key == topic)
            && self.set_topic_open(&line, true)
        {
            self.save_settings();
        }
    }

    /// `props.row`: `step` (±n, clamped) or `to` (a row key, `first`, `last`).
    pub(crate) fn act_props_row(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Ok(Some(key)) = string_param(p, "to")
            && key != "first"
            && key != "last"
        {
            self.ensure_row_visible(key, true);
        }
        if self.property_grid.sheet.is_none() {
            return Outcome::refused(key!("reason-no-sheet"));
        }
        let rows: Vec<String> = self.properties_rows().iter().map(|r| r.row.key.clone()).collect();
        if rows.is_empty() {
            return Outcome::refused(key!("reason-no-row"));
        }
        let here = self
            .properties_row()
            .and_then(|k| rows.iter().position(|r| *r == k))
            .unwrap_or(0);
        let at = if let Some(step) = p.get("step") {
            let Some(step) = step.as_i64() else {
                return failed(key!("error-bad-param"), &["step"]);
            };
            (here as i64).saturating_add(step).clamp(0, rows.len() as i64 - 1) as usize
        } else {
            match string_param(p, "to") {
                Err(e) => return e,
                Ok(Some("first")) => 0,
                Ok(Some("last")) => rows.len() - 1,
                Ok(Some(key)) => match rows.iter().position(|r| r == key) {
                    Some(i) => i,
                    None => return failed(key!("error-no-row"), &[key]),
                },
                Ok(None) => return failed(key!("error-missing-param"), &["step"]),
            }
        };
        self.property_grid.row = Some(rows[at].clone());
        self.property_grid.popup = None;
        // The refusal under a row that cannot be edited goes when the cursor leaves it (with an edit open, the error
        // is its field's).
        if self.property_grid.edit.is_none()
            && self
                .property_grid
                .error
                .as_ref()
                .is_some_and(|(row, _)| *row != rows[at])
        {
            self.property_grid.error = None;
        }
        Outcome::Done
    }

    /// `props.category`: the topic `category` (its id: `structure`, `more`) of the sheet's face, of the section `kind`
    /// where the id alone does not name it (a category of the generic face, a network port), else the focused row's
    /// topic, opened with `expanded` true and closed with false (else it toggles). What a person toggled is remembered
    /// per `<face>/<topic>` in the settings file. A focused Key row has no topic: nothing folds.
    pub(crate) fn act_props_category(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(sheet) = self.property_grid.sheet.clone() else {
            return Outcome::refused(key!("reason-no-sheet"));
        };
        let topics = self.properties_topics();
        let kind = match string_param(p, "kind") {
            Err(e) => return e,
            Ok(kind) => kind.map(str::to_owned),
        };
        if let Some(kind) = &kind
            && !sheet.sections.iter().any(|s| s.kind == *kind || s.key() == *kind)
        {
            return failed(key!("error-bad-param"), &["kind"]);
        }
        let in_kind = |t: &TopicLine| match (&kind, &t.section) {
            (Some(kind), Some(section)) => {
                section == kind || section.split('@').next() == Some(kind.as_str())
            }
            _ => true,
        };
        let topic = match string_param(p, "category") {
            Err(e) => return e,
            Ok(Some(id)) => match topics.iter().find(|t| t.id == id && in_kind(t)) {
                Some(t) => t.clone(),
                None => return failed(key!("error-bad-param"), &["category"]),
            },
            Ok(None) => {
                let Some(focused) = self.properties_row() else {
                    return Outcome::refused(key!("reason-no-row"));
                };
                let Some(Place::Topic(key)) = place_of(&sheet, &focused) else {
                    return Outcome::Done;
                };
                match topics.into_iter().find(|t| t.key == key) {
                    Some(t) => t,
                    None => return Outcome::Done,
                }
            }
        };
        let expand = p.get("expanded").and_then(Value::as_bool).unwrap_or(!topic.open);
        if self.set_topic_open(&topic, expand) {
            self.save_settings();
        }
        Outcome::Done
    }
}

#[cfg(test)]
pub(in crate::shell) mod tests {
    use std::path::Path;

    use ew_api::{Origin, Submit};
    use serde_json::json;

    use super::*;
    use crate::properties::{EditRoute, PendingEdit};
    use crate::shell::{Mode, ShellModel};

    /// A strip edit whose command cannot be kept is refused as every refused command is, in the window's language
    /// (it was a bare English sentence in both).
    #[test]
    fn a_strip_edit_whose_command_cannot_be_kept_reads_in_the_windows_language() {
        let refused = Err(ew_api::output::StripEditError::Command(CmdError::internal(
            "device.set: the parameters have no JSON form",
        )));
        assert_eq!(
            message_of(&refused),
            "An internal error stopped the command: device.set: the parameters have no JSON form"
        );
        assert!(strings::set_locale("nl"));
        let nl = message_of(&refused);
        assert!(strings::set_locale("en"));
        assert_eq!(
            nl,
            "Een interne fout stopte de opdracht: device.set: the parameters have no JSON form"
        );
    }

    /// A typed tag that changes only the letter or only the counter goes to that row; anything else to the
    /// Tag row.
    #[test]
    fn tag_edit_of_reads_the_letter_or_the_counter() {
        let letter = |v: &str| Some(("device/tag.letter", v.to_owned()));
        let counter = |v: &str| Some(("device/tag.counter", v.to_owned()));
        assert_eq!(tag_edit_of("-102F1", "F", "1", "-102K1"), letter("K"));
        assert_eq!(tag_edit_of("-102F1", "F", "1", " -102F2 "), counter("2"));
        assert_eq!(tag_edit_of("-X1031", "X", "1", "-X1032"), counter("2"));
        assert_eq!(tag_edit_of("-X1031", "X", "1", "-Y1031"), letter("Y"));
        assert_eq!(tag_edit_of("-102F1", "F", "1", "-102F1"), None, "the same tag");
        assert_eq!(tag_edit_of("-102F1", "F", "1", "-102K7"), None, "both changed");
        assert_eq!(tag_edit_of("-102F1", "F", "1", "-101F1"), None, "another page");
        assert_eq!(tag_edit_of("-102F1", "F", "1", "-102F1a"), None);
        assert_eq!(tag_edit_of("-102F1", "F", "", "-102F2"), None, "no counter");
    }

    pub(in crate::shell) fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    /// The grid never builds a command whose exposure is not `Edit`. A pending edit naming the `HumanOnly`
    /// `project.checks.set` (no row routes there, so only a forged edit can) is refused before any preview.
    #[test]
    fn a_human_only_command_is_refused_before_its_preview() {
        let mut shell = ShellModel::for_tests();
        let base = ew_testdir::Tmp::new("ew-d4");
        let dir = base.join("g.ew");
        let sample = Path::new(ew_testdir::SAMPLE);
        copy_dir(sample, &dir);
        assert_eq!(
            shell.dispatch("file.open", &json!({ "dir": dir.to_string_lossy() })),
            Outcome::Done
        );
        let before = shell.session_calls();
        let edit = PendingEdit {
            row: "project/settings.checks".into(),
            kind: "project".into(),
            targets: Vec::new(),
            route: EditRoute::SettingsMember {
                member: "checks".into(),
            },
            path: "settings.checks".into(),
            leaf: None,
            base: None,
            command: ew_api::AnyCommand {
                name: "project.checks.set".into(),
                params: json!({"release_scheme": "pre-delivery"}),
            },
            typed: String::new(),
            label: ew_api::Text::bare("Checks"),
        };
        assert_eq!(
            shell.lens_mut::<State>().run_edit(edit, false),
            Outcome::refused(key!("reason-human-only"))
        );
        let after = shell.session_calls();
        assert_eq!(after.preview_with, before.preview_with, "no preview");
        assert_eq!(after.commit, before.commit);
        assert_eq!(after.run_script, before.run_script);
        // A refusal at `/targets/<i>` names that target by its label, also among several targets.
        assert_eq!(
            shell.dispatch("select.set", &json!({"refs": ["tag:-101F1", "tag:-102F1"]})),
            Outcome::Done
        );
        let section = shell.property_grid.sheet().unwrap().sections[0].clone();
        let err = CmdError::invalid_params(
            "fields.set",
            "/targets/1",
            ew_commands::text!("refusal-params-detail", "refused"),
        );
        let labels: Vec<String> = section
            .targets
            .iter()
            .map(|t| {
                shell
                    .project
                    .as_ref()
                    .unwrap()
                    .session
                    .property_sheet(&[*t])
                    .header
                    .title
            })
            .collect();
        assert_eq!(
            shell.refusal(&err, Some(&section)).words(&Value::Null),
            format!("on {}: refused", labels[1])
        );
        assert!(labels.iter().all(|l| l.starts_with('-')), "{labels:?}");
        assert_eq!(
            shell
                .refusal(
                    &CmdError::invalid_params(
                        "fields.set",
                        "/value",
                        ew_commands::text!("refusal-params-detail", "bad"),
                    ),
                    None
                )
                .words(&Value::Null),
            "bad"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The shell's undo and redo carry its origin. A `project.checks.set` step committed from the GUI is
    /// refused to the headless script (`Origin::CmdLog`) with the history reason key, the session unchanged; the
    /// window's GUI origin undoes and redoes it.
    #[test]
    fn a_human_only_step_is_undone_only_in_the_window() {
        let mut shell = ShellModel::for_tests();
        let base = ew_testdir::Tmp::new("ew-ft404");
        let dir = base.join("g.ew");
        let sample = Path::new(ew_testdir::SAMPLE);
        copy_dir(sample, &dir);
        assert_eq!(
            shell.dispatch("file.open", &json!({ "dir": dir.to_string_lossy() })),
            Outcome::Done
        );
        assert_eq!(shell.mode, Mode::Headless);
        let cmd = AnyCommand {
            name: "project.checks.set".into(),
            params: json!({"release_scheme": "full"}),
        };
        let session = &mut shell.project.as_mut().unwrap().session;
        session
            .execute_with(&cmd, Submit::from(Origin::Gui))
            .expect("the GUI sets the release scheme");
        let cursor = |shell: &ShellModel| shell.project.as_ref().unwrap().session.history().cursor();
        let rev = |shell: &ShellModel| shell.project.as_ref().unwrap().session.world().rev;
        let (applied, at) = (cursor(&shell), rev(&shell));
        let refused = Outcome::refused(key!("reason-human-only-history"));
        assert_eq!(shell.dispatch("edit.undo", &Value::Null), refused);
        assert_eq!(
            (cursor(&shell), rev(&shell)),
            (applied, at),
            "a refused undo changes nothing"
        );
        assert_eq!(
            strings::text(key!("reason-human-only-history")),
            "Only a person undoes or redoes this step, in the window: it holds a human-only command that decides what \
             the checks report",
            "the reason says why, with no plan reference"
        );
        // The window's shell: a person drives it (the origin is `Origin::Gui` only there).
        shell.mode = Mode::Gui;
        shell.person = true;
        assert_eq!(shell.dispatch("edit.undo", &Value::Null), Outcome::Done);
        assert_eq!(cursor(&shell), applied - 1);
        shell.mode = Mode::Headless;
        let at = rev(&shell);
        assert_eq!(shell.dispatch("edit.redo", &Value::Null), refused);
        assert_eq!(
            (cursor(&shell), rev(&shell)),
            (applied - 1, at),
            "a refused redo changes nothing"
        );
        shell.mode = Mode::Gui;
        assert_eq!(shell.dispatch("edit.redo", &Value::Null), Outcome::Done);
        assert_eq!(cursor(&shell), applied);
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&base);
    }
}
