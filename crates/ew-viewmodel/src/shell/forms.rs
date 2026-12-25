// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The small forms' machinery: a form's fields and its table ([`FormDialog`], [`FormField`], [`FormTable`]), a form's
//! spec (`Spec`: its action, its title and its fields), the parameters a form sends, typing into a field and the fields
//! that follow it, Enter (`submit_form`: the action with the fields, a refusal kept under them), and the commit path of
//! a create (`host_create`: a preview, then the host's commit).
//!
//! Not here: the forms themselves (New page…, New section…, the settings forms, …) and their actions are in
//! `shell/creation.rs`; other dialogs (the part dialog, the print dialog) in their own files.

use ew_api::DynCommand;
use ew_api::output::Uuid;
use serde_json::{Map, Value};

use super::choices::ClosedChoices;
use super::creation::{MEDIUM_NEW, PAGE_GRID_FIT, PAGE_NEW, medium_preset};
use super::{Dialog, Mode, Outcome, failed};
use crate::key;
use crate::shell::Frame;
use crate::shell::supply_rows::{
    SupplyRows, follow_cell, follow_field, is_supply_form, origin_varies, says_untaken, tell_lines,
    typed_names,
};
use crate::shell::whole::Whole;
use crate::shell::whole::run_handler;
use crate::strings;
use crate::strings::Key;
use crate::tools::PreviewState;

/// One field of a creation action: its parameter, the key of its label, the values a choice field offers (none for
/// free text) and the value the dialog starts with.
#[derive(Clone, Copy)]
pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) label_key: Key<'static>,
    pub(super) choices: &'static ClosedChoices,
    pub(super) default: &'static str,
}

/// A creation action's form: its action, the title key and the fields in order.
pub(super) struct Spec {
    pub(super) action: &'static str,
    pub(super) title_key: Key<'static>,
    pub(super) fields: &'static [Field],
}

pub(super) const fn field(name: &'static str, label_key: Key<'static>) -> Field {
    Field {
        name,
        label_key,
        choices: &super::choices::NONE,
        default: "",
    }
}

/// One field of an open creation dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormField {
    /// The action parameter the field carries: a fixed word, or a path made at run time (a title block's field of the
    /// project's own, `page.prop.<key>`).
    pub name: std::borrow::Cow<'static, str>,
    /// The field's label in the person's own words (a field of the project's own): it stands for `label_key`'s.
    pub label: Option<String>,
    /// The key of the field's label.
    pub label_key: Key<'static>,
    /// The values a choice field offers, in order; empty for a free-text field.
    pub choices: &'static ClosedChoices,
    /// A choice list built at run time (the project's locations, the enclosure parts),
    /// each `(value, words)`: the action receives the value, the window shows the words. Empty for every other field.
    pub options: Vec<(String, String)>,
    /// The text of the field.
    pub value: String,
}

impl FormField {
    /// The field's label: the person's own words, else its key's text.
    pub fn label_text(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| strings::text(self.label_key).to_owned())
    }

    /// Whether the field is a yes-or-no choice (`false`, `true`), which the window draws as a check box.
    pub fn is_toggle(&self) -> bool {
        self.choices.values() == ["false", "true"]
    }

    /// The words of a run-time list of one value that is the field's own (Create enclosure's part on a location that
    /// has its enclosure): there is nothing to choose, and the window shows the words as text, not as a list of one.
    pub fn fixed(&self) -> Option<&str> {
        match self.options.as_slice() {
            [(value, words)] if *value == self.value => Some(words),
            _ => None,
        }
    }

    /// Whether the field is free text: no choice and no run-time option list. A form's first focus is its first text
    /// field, else its Primary (doc 16a §6.12).
    pub fn is_text(&self) -> bool {
        self.choices.is_empty() && self.options.is_empty()
    }
}

/// A creation dialog: the action Enter dispatches with the fields, the title key, the fields, and the refusal of the
/// last attempt.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormDialog {
    /// The action the dialog dispatches (`page.new`).
    pub action: &'static str,
    /// The key of the dialog's title.
    pub title_key: Key<'static>,
    /// The key of the button Enter presses (`Create`; the renumber dialogs: `Renumber`).
    pub ok_key: Key<'static>,
    /// The fields in order.
    pub fields: Vec<FormField>,
    /// What the last attempt was refused with, shown under the fields ([`strings::Kept::words`]).
    pub error: Option<strings::Kept>,
    /// The table under the fields (Save as macro's value sets), `None` for a form without one.
    pub table: Option<FormTable>,
}

impl FormDialog {
    /// Whether it is a revision's dialog (approve, release, withdraw): the release gate's list stands under its body,
    /// Enter presses its primary button, and the answer is dated (the window reads the date, the shell never does).
    pub fn revision(&self) -> bool {
        crate::actions::dated(self.action)
    }

    /// The line under field `field`, if it has one (Renumber pages' Start says that the section dividers
    /// keep their numbers).
    pub fn note(&self, field: &str) -> Option<&'static str> {
        match (self.action, field) {
            ("pages.renumber", "start") => Some(strings::text(key!("form-renumber-start-note"))),
            ("cable.from_wires", "type") => Some(strings::text(key!("form-cable-type-note"))),
            // The length can wait.
            ("cable.from_wires" | "bus.cable", "length") => {
                Some(strings::text(key!("form-cable-length-note")))
            }
            // Create enclosure with no location to propose: what to do, under its empty list.
            ("layout.enclosure_new", "location")
                if (self.fields.iter()).any(|f| f.name == "location" && f.value.is_empty()) =>
            {
                Some(strings::text(key!("reason-enclosure-location")))
            }
            // What the chosen check level stops, in the words of the wizard's step.
            ("project.check_level", "level") => self
                .fields
                .iter()
                .find(|f| f.name == "level")
                .and_then(|f| crate::wizard::level_sentence(&f.value)),
            // What the chosen type is for: a page's (`form-page-type-note-<type>`) or a list's (its tip in Report
            // block…).
            ("page.new", "type") => self
                .fields
                .iter()
                .find(|f| f.name == "type")
                .and_then(|f| page_type_tip(&f.value)),
            // Add hole here…'s Size says its unit and an example for the kind chosen (`form-hint-feature-size-<kind>`).
            ("layout.feature_add", "size") => self
                .fields
                .iter()
                .find(|f| f.name == "kind")
                .and_then(|f| strings::lookup(&format!("form-hint-feature-size-{}", f.value))),
            // The supply form's Voltage says when no conductor takes it, else what it is of the system chosen; the own
            // names how they are typed.
            (SUPPLY_PLACE | "ip.supply_in", "voltage") if says_untaken(self) => {
                Some(strings::text(key!("supply-voltage-untaken")))
            }
            (SUPPLY_PLACE | "ip.supply_in", "voltage") => {
                let three =
                    (self.fields.iter()).any(|f| f.name == "system" && f.value.starts_with("supply_3p"));
                Some(strings::text(if three {
                    key!("supply-voltage-phases")
                } else {
                    key!("supply-voltage-hint")
                }))
            }
            (SUPPLY_PLACE | "ip.supply_in", "names") => Some(strings::text(key!("supply-names-hint"))),
            // Every other field says what it changes, with an example, where its form has the text
            // `form-hint-<action>-<field>`.
            _ => strings::lookup(&format!("form-hint-{}-{field}", self.action).replace(['.', '_'], "-")),
        }
    }

    /// The field the table stands under, for a form whose table is not its last part (the supply form's conductors, before
    /// where they come from).
    pub fn table_after(&self) -> Option<&'static str> {
        is_supply_form(self).then_some("voltage")
    }

    /// Whether the closed choice `field` is drawn as a segmented control (Fluid settings…' Numbering: None | Per page).
    pub fn segmented(&self, field: &str) -> bool {
        matches!((self.action, field), ("fluid.settings", "line_tags"))
    }

    /// The words of `choice` of the closed choice `field`: the form's own (`form-choice-<action>-<field>-<choice>`,
    /// Numbering's "Per page"), else the choice's.
    pub fn choice_words(&self, field: &str, choice: &str) -> String {
        strings::lookup(&format!("form-choice-{}-{field}-{choice}", self.action).replace(['.', '_'], "-"))
            .map_or_else(|| strings::choice_text(choice), str::to_owned)
    }

    /// The unit after the text field `field` (Cut allowance per end's "mm"): its `form-unit-<action>-<field>` text.
    pub fn unit(&self, field: &str) -> Option<&'static str> {
        strings::lookup(&format!("form-unit-{}-{field}", self.action).replace(['.', '_'], "-"))
    }

    /// What the empty text field `field` shows in grey: the value the program takes while it is empty (Fluid settings…'
    /// Leakage allowance "10", doc 11 §7), or that the infeeds the supply form stands at differ in it.
    pub fn placeholder(&self, field: &str) -> Option<String> {
        if let Some((count, new)) = origin_varies(self, field) {
            let varies = strings::format(key!("props-varies"), &[&count.to_string()]);
            return Some(match new.as_str() {
                "" => varies,
                new => strings::format(key!("supply-varies-new"), &[&varies, new]),
            });
        }
        let absent = match (self.action, field) {
            ("fluid.settings", "leakage") => ew_api::AIR_LEAKAGE,
            ("fluid.settings", "load_warning") => ew_api::AIR_LOAD_WARNING,
            _ => return None,
        };
        Some(strings::decimal(&absent.to_string()))
    }

    /// Whether the field `field` shows for what the form holds now: Label file…'s Delimiter for a CSV only;
    /// Wire colours and sizes…' First page for a separate page only; New page…'s section, place, grid and structure
    /// for a page only, not for a list (a list's pages are in the section that holds its folio); Terminal…'s Tag of a new
    /// strip for a new strip only, and its PE for a PE beside other names; Move to location…'s
    /// mark of the layout page's selection never; every other field always.
    pub fn shows(&self, field: &str) -> bool {
        match (self.action, field) {
            ("page.new", "section" | "place" | "grid" | "function" | "location" | "surface") => !self
                .fields
                .iter()
                .any(|f| f.name == "type" && super::creation::is_list_kind(&f.value)),
            ("labels.columns", "delimiter") => {
                self.fields.iter().any(|f| f.name == "file" && f.value == "csv")
            }
            // An existing strip has its tag.
            ("tool.place_terminal", "tag") => {
                self.fields.iter().any(|f| f.name == "strip" && f.value == "new")
            }
            // A PE beside other names: which kind it is.
            ("tool.place_terminal", "earth") => asks_for_earth(self),
            ("report_block.wire_standard", "folio") => {
                self.fields.iter().any(|f| f.name == "place" && f.value == "page")
            }
            // Move to location… on a layout page carries that it moves the devices selected there.
            ("devices.set_location", "selected") => false,
            _ => true,
        }
    }
}

/// The value of the location choice "New location" ([`new_location_option`]): a location node made with the code of the
/// field under it. A location's own value is its ID, so the word never names one.
pub(in crate::shell) const NEW_LOCATION: &str = "new";

/// The choice "New location" of a form's list of locations: the first of Create enclosure's, the last of the others'.
pub(in crate::shell) fn new_location_option() -> (String, String) {
    (
        NEW_LOCATION.to_owned(),
        strings::text(key!("enclosure-new-location")).to_owned(),
    )
}

/// The field of the new location's code of a form that offers one ([`new_location_option`]), under its location: there
/// while the location is "New location" (with `code` proposed when it comes), gone for an existing one.
pub(in crate::shell) fn new_location_field(form: &mut FormDialog, code: &str) {
    let new = form.fields.iter().any(|f| {
        f.name == "location" && f.value == NEW_LOCATION && f.options.iter().any(|(v, _)| v == NEW_LOCATION)
    });
    let at = form.fields.iter().position(|f| f.name == "new_location");
    match (new, at) {
        (true, None) => {
            let after = form
                .fields
                .iter()
                .position(|f| f.name == "location")
                .map_or(0, |i| i + 1);
            form.fields.insert(
                after,
                FormField {
                    label: None,
                    name: "new_location".into(),
                    label_key: key!("form-enclosure-new-location"),
                    choices: &super::choices::NONE,
                    options: Vec::new(),
                    value: code.to_owned(),
                },
            );
        }
        (false, Some(i)) => {
            form.fields.remove(i);
        }
        _ => {}
    }
}

/// The action of Copy pages… (its form dispatches it).
pub(in crate::shell) const COPY_PAGES: &str = "pages.copy";

/// The action of New cable….
pub(in crate::shell) const CABLE_NEW: &str = "cable.new";

/// The action of Cable….
pub(in crate::shell) const CABLE_FROM_WIRES: &str = "cable.from_wires";

/// The action of a bus line's Cable form.
pub(in crate::shell) const BUS_CABLE: &str = "bus.cable";

/// Whether `form` is a Cable form whose list of cable types ends in New cable type… (Cable… from wires, New cable…).
pub(in crate::shell) fn chooses_cable_type(form: &FormDialog) -> bool {
    [CABLE_NEW, CABLE_FROM_WIRES].contains(&form.action) && form.fields.iter().any(|f| f.name == "part")
}

/// The value of New cable type…, the entry near the top of a Cable form's list of cable types: it opens Parts on a
/// new cable part (the start `cable`), never names a part (a part number has no angle brackets).
pub(in crate::shell) const NEW_CABLE_TYPE: &str = "<new cable type>";

/// The value of New enclosure…, the last entry of Create enclosure's list of parts: it opens Parts on a new enclosure,
/// never names a part.
pub(in crate::shell) const NEW_ENCLOSURE: &str = "<new enclosure>";

/// The first part of Create enclosure's list; `None` where it offers New enclosure… alone.
pub(in crate::shell) fn first_part(options: &[(String, String)]) -> Option<String> {
    (options.iter().map(|(v, _)| v))
        .find(|v| *v != NEW_ENCLOSURE)
        .cloned()
}

/// Prefix of an unchoosable cable part in Cable…'s list (shown greyed with its reason so nothing is omitted silently).
pub(in crate::shell) const SKIPPED_CABLE_PREFIX: &str = "<unfit cable>:";

/// The one lookup turning what stands in "Size or part number" (`type_text`) into the matching choice in Cable…'s
/// `part` list (empty string for "No part" when `type_text` is a written size or matches no cable part).
pub(in crate::shell) fn cable_part_choice(options: &[(String, String)], type_text: &str) -> String {
    let trimmed = type_text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    options
        .iter()
        .find(|(v, _)| {
            let bare = v.strip_prefix(SKIPPED_CABLE_PREFIX).unwrap_or(v.as_str());
            !bare.is_empty() && v != NEW_CABLE_TYPE && bare.eq_ignore_ascii_case(trimmed)
        })
        .map(|(v, _)| v.clone())
        .unwrap_or_default()
}

/// The one rendering of a [`ew_api::window::CableRefused`] (used by greyed rows, live typing and Apply).
pub(in crate::shell) fn cable_refused_text(refused: &ew_api::window::CableRefused) -> String {
    let args: Vec<&str> = refused.args.iter().map(String::as_str).collect();
    strings::format(Key::run_time(refused.key), &args)
}

/// The value of New bus cable… and New plug…, the last entry of a bus line's Cable form's lists of cables and plugs:
/// it opens Parts on a new cable or plug for the bus, never names a part.
pub(in crate::shell) const NEW_BUS_PART: &str = "<new bus part>";

/// The action of Supply.
pub(in crate::shell) const SUPPLY_PLACE: &str = "supply.place";

/// The tick Pre-assembled the data say for the new cable of Cable…'s form `form` as its type stands
/// (`Session::maker_made`); `None` for a form on a cable that exists, whose tick is its own.
fn proposed_tick(
    session: &ew_api::Session,
    wires: &[Uuid],
    form: &crate::shell::FormDialog,
) -> Option<String> {
    let of = |name: &str| form.fields.iter().find(|f| f.name == name);
    of("part")?;
    Some(session.maker_made(wires, &of("type")?.value).to_string())
}

/// The rows' cores of Cable…'s table after its type changed: a wire that is a cable's core already keeps it where
/// the new type has that core, and every other wire takes a core as the form proposes it for the new type
/// (`Session::assign_cores`, by the potential of the row's wire, `wires` in the rows' order), so a core typed by hand
/// for a wire not yet in a cable is proposed again; a text that is no type yet changes nothing.
pub(in crate::shell) fn retype(
    session: Option<&ew_api::Session>,
    wires: &[Uuid],
    form: &mut crate::shell::FormDialog,
) {
    let Some(session) = session else {
        return;
    };
    let Some((cores, _)) = form.fields.iter().find(|f| f.name == "type").and_then(|f| {
        let cable = wires.iter().find_map(|w| session.cable_of_wire(*w));
        session.cable_type(cable, wires, &f.value)
    }) else {
        return;
    };
    let Some(table) = &mut form.table else {
        return;
    };
    let rows: Vec<(Uuid, String)> = table
        .rows
        .iter()
        .zip(wires)
        .map(|(r, w)| {
            // A wire that is a cable's core already keeps it; a wire not yet in a cable is proposed afresh for the
            // new type, or the neutral would stay on the brown core that a type without a blue one gave it.
            let core = if session.cable_of_wire(*w).is_some() {
                r.cells.first().cloned().unwrap_or_default()
            } else {
                String::new()
            };
            (*w, core)
        })
        .collect();
    for (row, (_, core)) in table.rows.iter_mut().zip(session.assign_cores(&cores, &rows)) {
        if let Some(cell) = row.cells.first_mut() {
            *cell = core;
        }
    }
    // A new cable (its form asks for a part) says at once why a cable part cannot take these wires (the same
    // sentence as the greyed row and Apply), or which wire a written type leaves without a core.
    if form.fields.iter().any(|f| f.name == "part") {
        let typed = form
            .fields
            .iter()
            .find(|f| f.name == "type")
            .map_or("", |f| f.value.as_str());
        if let Some(skip) = session.cable_part_skip(wires, typed) {
            let refused = skip.refused();
            let args: Vec<ew_api::TextArg> = refused.args.into_iter().map(Into::into).collect();
            form.error = Some(strings::keyed(Key::run_time(refused.key), args).into());
        } else {
            let rows: Vec<(String, String)> = table
                .rows
                .iter()
                .map(|r| (r.key.clone(), r.cells.first().cloned().unwrap_or_default()))
                .collect();
            if let Some(message) = coreless(&cores, &rows) {
                form.error = Some(message.into());
            }
        }
    }
}

/// Why the first of `rows` (a wire in words, its core) has no core of the type `cores`, in a sentence: the type's
/// only free cores are green-yellow, kept for a protective conductor, or it has none free; `None` when every row has
/// a core.
pub(in crate::shell) fn coreless(
    cores: &[ew_api::window::TypeCore],
    rows: &[(String, String)],
) -> Option<ew_api::Text> {
    let (wire, _) = rows.iter().find(|(_, core)| core.trim().is_empty())?;
    let free_green_yellow = cores
        .iter()
        .filter(|c| !rows.iter().any(|(_, core)| core.trim() == c.core))
        .any(ew_api::window::TypeCore::green_yellow);
    Some(if free_green_yellow {
        strings::keyed(key!("error-cable-wire-no-core-pe"), vec![wire.clone().into()])
    } else {
        strings::keyed(
            key!("error-cable-wire-no-core"),
            vec![wire.clone().into(), cores.len().to_string().into()],
        )
    })
}

/// What a type of New page… is for: a page type's note (`form-page-type-note-<type>`), a list's tip as Report block…
/// gives it (`report-kind-tip-<kind>`).
fn page_type_tip(value: &str) -> Option<&'static str> {
    let word = value.replace('_', "-");
    strings::lookup(&format!("form-page-type-note-{word}"))
        .or_else(|| strings::lookup(&format!("report-kind-tip-{word}")))
}

impl Frame {
    /// Descriptive hover tooltip for one option `choice` of a form field (`page.new` types and
    /// `report_block.new` kinds).
    pub fn form_choice_tip(&self, form: &FormDialog, field: &str, choice: &str) -> Option<String> {
        match (form.action, field) {
            ("page.new", "type") => page_type_tip(choice).map(str::to_owned),
            ("report_block.new", "kind") => {
                strings::lookup(&format!("report-kind-tip-{}", choice.replace('_', "-"))).map(str::to_owned)
            }
            _ => None,
        }
    }

    /// Whether option `choice` of field `field` in `form` is shown disabled (cannot be chosen, only explains why).
    pub fn form_option_disabled(&self, form: &FormDialog, field: &str, choice: &str) -> bool {
        form.action == CABLE_FROM_WIRES && field == "part" && choice.starts_with(SKIPPED_CABLE_PREFIX)
    }

    /// The heading a form's list shows over its option `choice` where the option starts a group: Report block…'s
    /// kinds and the lists of New page…'s types under the headings of the lists
    /// ([`super::creation::report_kind_heading`]), New page…'s page types under Pages, Add accessory's parts that say
    /// no kind under Kind not said, Cable…'s fitting and unchoosable cable types; `None` for an option of the group
    /// of the option before it and for every other list.
    pub fn form_option_heading(&self, form: &FormDialog, field: &str, choice: &str) -> Option<String> {
        if form.action == CABLE_FROM_WIRES && field == "part" {
            let options = &form.fields.iter().find(|f| f.name == field)?.options;
            let is_fit =
                |v: &str| !v.is_empty() && v != NEW_CABLE_TYPE && !v.starts_with(SKIPPED_CABLE_PREFIX);
            let fit_count = options.iter().filter(|(v, _)| is_fit(v)).count();
            let skip_count = options
                .iter()
                .filter(|(v, _)| v.starts_with(SKIPPED_CABLE_PREFIX))
                .count();
            let first_fit = options.iter().find(|(v, _)| is_fit(v)).map(|(v, _)| v.as_str());
            let first_skip = options
                .iter()
                .find(|(v, _)| v.starts_with(SKIPPED_CABLE_PREFIX))
                .map(|(v, _)| v.as_str());
            if first_fit == Some(choice) && skip_count > 0 {
                return Some(strings::format(
                    key!("form-cable-heading-fit"),
                    &[&fit_count.to_string(), &skip_count.to_string()],
                ));
            }
            if first_skip == Some(choice) {
                return Some(strings::format(
                    key!("form-cable-heading-unfit"),
                    &[&skip_count.to_string()],
                ));
            }
            return None;
        }
        // Add accessory's Part: Kind not said over the parts that say no kind.
        if let Some(session) = self.project_session()
            && let Some(heading) = accessory_part_heading(session, form, field, choice)
        {
            return Some(heading);
        }
        if !matches!(
            (form.action, field),
            ("report_block.new", "kind") | ("page.new", "type")
        ) {
            return None;
        }
        let heading = |value: &str| {
            super::creation::report_kind_heading(value).map_or_else(
                || strings::text(key!("form-page-type-heading-pages")).to_owned(),
                |(_, words)| words,
            )
        };
        let options = &form.fields.iter().find(|f| f.name == field)?.options;
        let at = options.iter().position(|(value, _)| value == choice)?;
        let this = heading(choice);
        let before = at.checked_sub(1).map(|i| heading(&options[i].0));
        (before.as_ref() != Some(&this)).then_some(this)
    }
}

/// An editable table of a form (the value sets of Save as macro, doc 16a section 6.21's look): a named first
/// column and one column per variable. Submit carries it as the JSON parameter `name`: one object per row,
/// `{"name": <first column>, "values": {<column>: <cell>}}`, blank cells left out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormTable {
    /// The action parameter the table carries (`value_sets`).
    pub name: &'static str,
    /// The key of the table's heading (`Value sets`).
    pub heading_key: Key<'static>,
    /// Whether the rows are given (the Cable form's wires): no row is added or removed and the first column is not
    /// edited.
    pub fixed: bool,
    /// The key of the first column's header (`Value set`).
    pub key_label: Key<'static>,
    /// The key of the button under a table that is not fixed, which adds a row (`Add value set`).
    pub add_key: Key<'static>,
    /// The columns after the first: the variable's name and its type's word (`number`), which types the cells.
    pub columns: Vec<(String, String)>,
    /// The rows in order.
    pub rows: Vec<FormRow>,
    /// The run-time lists of the columns whose cells are chosen, not typed, each `(value, words)`: the first column's
    /// at 0, then one per column (Fluid settings…' locations); an empty list for a typed column, none at all for a
    /// table without lists.
    pub lists: Vec<Vec<(String, String)>>,
    /// What the form What comes in here remembers of its rows; nothing in every other form.
    pub supply: SupplyRows,
}

/// The type word of a [`FormTable`] column of ticks (Give location's devices): a cell is a tick box, [`TICKED`] when
/// ticked, empty when not.
pub const TICK: &str = "tick";

/// The text of a ticked cell of a [`TICK`] column.
pub const TICKED: &str = "yes";

/// The text of a cell of a [`TICK`] column that cannot be ticked: its row says why, and stands greyed.
pub const NO_TICK: &str = "no";

/// One row of a [`FormTable`]: the first column's text and one cell text per column.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormRow {
    /// The first column's text (a value set's name).
    pub key: String,
    /// One text per column of the table, in order.
    pub cells: Vec<String>,
}

impl FormTable {
    /// Whether the first column is typed: every table that adds rows, and the conductors that are given by their number
    /// alone (Supply…).
    pub fn keys_typed(&self) -> bool {
        !self.fixed || (self.name == "conductors" && self.columns.len() == 2)
    }

    /// The table as its action parameter (see [`FormTable`]).
    fn param(&self) -> Value {
        Value::Array(
            self.rows
                .iter()
                .map(|r| {
                    let values: Map<String, Value> = self
                        .columns
                        .iter()
                        .zip(&r.cells)
                        .filter(|(_, cell)| !cell.trim().is_empty() && *cell != NO_TICK)
                        .map(|((col, _), cell)| (col.clone(), Value::String(cell.trim().to_owned())))
                        .collect();
                    serde_json::json!({ "name": r.key.trim(), "values": values })
                })
                .collect(),
        )
    }
}

impl Spec {
    /// The dialog of this form, its fields taken from the parameters given (else their defaults).
    pub(super) fn dialog(&self, p: &Map<String, Value>) -> FormDialog {
        FormDialog {
            action: self.action,
            title_key: self.title_key,
            ok_key: key!("dialog-create"),
            fields: self
                .fields
                .iter()
                .map(|f| FormField {
                    label: None,
                    name: f.name.into(),
                    label_key: f.label_key,
                    choices: f.choices,
                    options: Vec::new(),
                    value: text_param(p, f.name)
                        .ok()
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| f.default.to_owned()),
                })
                .collect(),
            error: None,
            table: None,
        }
    }
}

/// A text parameter: a string (a number is its decimal text), `""` when it is absent or null; `Err` for any other type.
pub(super) fn text_param(p: &Map<String, Value>, name: &str) -> Result<String, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(s.trim().to_owned()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// A text parameter of a settings form, which a call may leave out: `None` when it is absent or null (the stored value
/// stays), else its text (empty clears the value); `Err` for any other type.
pub(super) fn given_text(p: &Map<String, Value>, name: &str) -> Result<Option<String>, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => text_param(p, name).map(Some),
    }
}

/// A yes-or-no parameter of a settings form (`true`, `"true"`, `false`, `"false"`): `None` when it is absent.
pub(super) fn given_flag(p: &Map<String, Value>, name: &str) -> Option<bool> {
    match p.get(name) {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => Some(s == "true"),
        _ => None,
    }
}

/// Doc 16a §8 item 5: a form's common refusal reasons, each with the key of what to do next.
const NEXT_STEPS: [(Key<'static>, Key<'static>); 3] = [
    (key!("reason-read-only"), key!("form-step-read-only")),
    (key!("reason-no-page"), key!("form-step-no-page")),
    (
        key!("reason-no-devices-selected"),
        key!("form-step-no-devices-selected"),
    ),
];

/// The text a refused form shows: the reason, and what to do next where [`NEXT_STEPS`] has it.
fn refusal_text(reason: &ew_api::Text) -> ew_api::Text {
    match NEXT_STEPS.iter().find(|(r, _)| reason == r) {
        Some(&(_, step)) => strings::keyed(
            key!("form-refused-step"),
            vec![reason.clone().into(), strings::keyed(step, Vec::new()).into()],
        ),
        None => reason.clone(),
    }
}

impl Whole {
    /// Sets the text of field `name` of the open creation dialog (a keystroke or a choice) and clears the last refusal.
    pub fn set_form_field(&mut self, name: &str, value: &str) {
        // New cable type… of a Cable form's list of types and New enclosure… of Create enclosure's open Parts on a new
        // part of that kind; Save comes back with it chosen.
        let start = match &self.dialog {
            Some(Dialog::Form(f)) if name == "part" => match value {
                NEW_CABLE_TYPE if chooses_cable_type(f) => Some("cable"),
                NEW_ENCLOSURE if f.action == "layout.enclosure_new" => Some("enclosure"),
                _ => None,
            },
            _ => None,
        };
        if let Some(start) = start {
            let _ = run_handler!(
                self,
                "parts.new",
                &Map::from_iter([("start".to_owned(), Value::from(start))])
            );
            return;
        }
        // An unchoosable cable row explains why it is left out; clicking it does not choose it.
        if name == "part" && value.starts_with(SKIPPED_CABLE_PREFIX) && self.in_form_of(CABLE_FROM_WIRES) {
            return;
        }
        // A bus line's Cable form: New bus cable… and New plug… open Parts on a new cable or plug for the
        // line's bus; another cable chosen shows its tag.
        if let Some(Dialog::Form(f)) = &self.dialog
            && f.action == BUS_CABLE
        {
            if value == NEW_BUS_PART && ["part", "plug_a", "plug_b"].contains(&name) {
                let lines = self.selected_bus_lines();
                let bus = self
                    .project
                    .as_ref()
                    .map(|p| p.session.bus_cable_form(&lines).system)
                    .unwrap_or_default();
                let start = if name == "part" { "cable" } else { "plug" };
                let params = Map::from_iter([
                    ("start".to_owned(), Value::from(start)),
                    ("bus".to_owned(), Value::String(bus)),
                    ("field".to_owned(), Value::String(name.to_owned())),
                ]);
                let _ = run_handler!(self, "parts.new", &params);
                return;
            }
            if name == "cable" {
                self.bus_cable_chosen(value);
            }
        }
        let cable_rows = (["type", "part"].contains(&name)
            && matches!(&self.dialog, Some(Dialog::Form(f)) if f.action == "cable.from_wires"))
        .then(|| self.cable_row_wires());
        if name == "pre_assembled" && self.in_form_of("cable.from_wires") {
            self.set_cable_tick();
        }
        let tick_set = self.cable_tick_set();
        // The code of a new location comes and goes with the choice "New location", a cabinet's proposed. Create
        // enclosure's part choices follow the location: the part of its enclosure alone, where it has one; so do the
        // ticks of Give location….
        let locates = self.in_form_of("layout.locate_devices");
        let code = (name == "location").then(|| {
            if locates || self.in_form_of("devices.set_location") {
                String::new()
            } else {
                self.proposed_location_code()
            }
        });
        let ticks = (name == "location" && locates).then(|| self.locate_ticks(value));
        let enclosure_parts = (name == "location" && self.in_form_of("layout.enclosure_new"))
            .then(|| self.enclosure_part_choices(value));
        // The grid question counts again for another grid.
        if name == "grid" && self.in_form_of(PAGE_GRID_FIT.action) {
            self.refresh_grid_fit(value);
        }
        // New page's folio follows its section to the section's first free folio (it stayed 3 for section 2), its
        // kind and its place to the proposal for them unless a number was typed.
        let free = (name == "section" && self.in_form_of(PAGE_NEW.action))
            .then(|| self.section_free_folio(value))
            .flatten();
        let refolio = if matches!(name, "type" | "place") && self.in_form_of(PAGE_NEW.action) {
            self.page_refolio(name, value)
        } else {
            None
        };
        let frame: &mut Frame = self;
        if let Some(Dialog::Form(form)) = &mut frame.dialog {
            let session = frame.project.as_ref().map(|p| &p.session);
            if let Some(f) = form.fields.iter_mut().find(|f| f.name == name) {
                value.clone_into(&mut f.value);
            }
            form.error = None;
            // Cable…'s cores follow its type; a cable part chosen is the type. So does the tick Pre-assembled of a new
            // cable, until a person sets it.
            if let Some(wires) = &cable_rows {
                if name == "part"
                    && !value.is_empty()
                    && let Some(t) = form.fields.iter_mut().find(|f| f.name == "type")
                {
                    t.value = value.to_owned();
                }
                // A typed cable number selects its matching part in the list; a typed size selects "No part".
                if name == "type"
                    && let Some(p) = form.fields.iter_mut().find(|f| f.name == "part")
                {
                    p.value = cable_part_choice(&p.options, value);
                }
                retype(session, wires, form);
                if !tick_set
                    && let Some(tick) = session.and_then(|s| proposed_tick(s, wires, form))
                    && let Some(f) = form.fields.iter_mut().find(|f| f.name == "pre_assembled")
                {
                    f.value = tick;
                }
            }
            if let Some(code) = code {
                new_location_field(form, &code);
            }
            if let (Some(ticks), Some(table)) = (ticks, &mut form.table) {
                for (row, tick) in table.rows.iter_mut().zip(ticks) {
                    row.cells = vec![tick];
                }
            }
            if let Some((options, held)) = enclosure_parts
                && let Some(f) = form.fields.iter_mut().find(|f| f.name == "part")
            {
                let kept = options.iter().any(|(v, _)| *v == f.value);
                f.value = held
                    .or_else(|| kept.then(|| f.value.clone()))
                    .or_else(|| first_part(&options))
                    .unwrap_or_default();
                f.options = options;
            }
            if is_supply_form(form) {
                let project = session.and_then(ew_api::Session::project_supply);
                follow_field(form, name, project.as_ref());
                tell_lines(form, session);
            }
            // Copy pages takes a folio offset or a folio to go after, never both: typing into one clears the other.
            if form.action == COPY_PAGES
                && !value.trim().is_empty()
                && let Some(other) = match name {
                    "offset" => Some("after"),
                    "after" => Some("offset"),
                    _ => None,
                }
                && let Some(f) = form.fields.iter_mut().find(|f| f.name == other)
            {
                f.value.clear();
            }
            if let Some(free) = free
                && let Some(f) = form.fields.iter_mut().find(|f| f.name == "folio")
            {
                f.value = free.to_string();
            }
            if let Some((folio, section)) = &refolio {
                for f in &mut form.fields {
                    match &*f.name {
                        "folio" => f.value.clone_from(folio),
                        "section" => f.value.clone_from(section),
                        _ => {}
                    }
                }
            }
            // A list hides New page's section and grid: what a page's proposal put in them is not made the list's.
            if form.action == PAGE_NEW.action && name == "type" && super::creation::is_list_kind(value) {
                for f in &mut form.fields {
                    if matches!(&*f.name, "section" | "grid") {
                        f.value.clear();
                    }
                }
            }
            // New medium…'s usual medium fills its name, pressure and kind, all still to be changed.
            if form.action == MEDIUM_NEW.action
                && name == "preset"
                && let Some((words, p_nom, kind)) = medium_preset(value)
            {
                for f in &mut form.fields {
                    match &*f.name {
                        "name" => f.value.clone_from(&words),
                        "p_nom" => p_nom.clone_into(&mut f.value),
                        "discipline" => kind.clone_into(&mut f.value),
                        _ => {}
                    }
                }
            }
        }
        // Terminal…'s Kind and Part follow each other.
        if self.in_form_of("tool.place_terminal") {
            self.terminal_form_follow(name);
        }
        // Add accessory's Part follows its What.
        if self.in_form_of("strip.add_accessory") {
            self.accessory_form_follow(name);
        }
        // What it is…'s pins follow the function.
        if self.in_form_of("symbol.set_function") {
            self.element_form_follow(name);
        }
        if let Some((folio, _)) = refolio {
            let at = self.tools.page_proposal.as_ref().and_then(|p| p.1.clone());
            self.tools.page_proposal = Some((folio, at));
            self.page_place_options();
        } else if matches!(name, "folio" | "section") && self.in_form_of(PAGE_NEW.action) {
            // The Place choice names the page the folio in the field stands after, as the line under it does.
            self.page_place_options();
            self.page_structure_options();
        } else if name == "kind" && self.in_form_of(super::creation::STRUCTURE_NEW.action) {
            self.structure_new_form_refresh();
        }
        // Add sensors…' line under its part follows its ticks and its part.
        if self.in_form_of(super::creation::ADD_SENSORS.action) {
            self.refresh_sensor_adds();
        }
    }
}

impl Frame {
    /// Sets the first-column text (`column` `None`, a rename) or a cell of row `row` of the open form's table, and
    /// clears the last refusal; a row or column the table does not have, and a tick that cannot be set ([`NO_TICK`]),
    /// change nothing.
    pub fn set_form_table_cell(&mut self, row: usize, column: Option<usize>, value: &str) {
        let supply = matches!(&self.dialog, Some(Dialog::Form(form)) if is_supply_form(form));
        let project = (self.project_session().filter(|_| supply)).and_then(ew_api::Session::project_supply);
        if let Some(Dialog::Form(form)) = &mut self.dialog
            && let Some(table) = &mut form.table
            && let Some(r) = table.rows.get_mut(row)
        {
            let was = r.clone();
            let slot = match column {
                None => Some(&mut r.key),
                Some(c) => r.cells.get_mut(c),
            };
            if let Some(slot) = slot.filter(|s| *s != NO_TICK) {
                value.clone_into(slot);
                form.error = None;
                if is_supply_form(form) {
                    follow_cell(form, row, &was, project.as_ref());
                }
            }
        }
    }

    /// Adds a row to the open form's table, its cells blank: a value set named `Set <n>` with the lowest `n` from the
    /// row count up that no row has; a row of another table (Copy pages…'s texts to change) with its first cell blank
    /// too, to be filled (a name there read as a text to change).
    pub fn add_form_table_row(&mut self) {
        if let Some(Dialog::Form(form)) = &mut self.dialog
            && let Some(table) = &mut form.table
        {
            let key = if table.name == "value_sets" {
                (table.rows.len() + 1..)
                    .map(|n| strings::format(key!("form-value-set-new"), &[&n.to_string()]))
                    .find(|k| table.rows.iter().all(|r| r.key.trim() != k))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            // A chosen cell starts at its list's first value (Fluid settings…' first location, Same location).
            let first = |i: usize| {
                (table.lists.get(i))
                    .and_then(|l| l.first())
                    .map(|(v, _)| v.clone())
            };
            let key = first(0).unwrap_or(key);
            let cells = (1..=table.columns.len())
                .map(|i| first(i).unwrap_or_default())
                .collect();
            table.rows.push(FormRow { key, cells });
            form.error = None;
        }
    }

    /// Removes row `row` of the open form's table; a row it does not have changes nothing.
    pub fn remove_form_table_row(&mut self, row: usize) {
        if let Some(Dialog::Form(form)) = &mut self.dialog
            && let Some(table) = &mut form.table
            && row < table.rows.len()
        {
            table.rows.remove(row);
            form.error = None;
        }
    }
}

impl Whole {
    /// Enter in the creation dialog (or its Create button): the dialog's action with its non-empty fields as parameters
    /// (and its table's rows). A refusal stays in the dialog, its reason shown in the form;
    /// success closes it.
    pub fn submit_form(&mut self) -> Outcome {
        let Some(Dialog::Form(form)) = &self.dialog else {
            return Outcome::Done;
        };
        let action = form.action;
        let mut params: Map<String, Value> = form
            .fields
            .iter()
            .filter(|f| !f.value.trim().is_empty())
            .map(|f| (f.name.to_string(), Value::String(f.value.trim().to_owned())))
            .collect();
        if let Some(table) = &form.table {
            params.insert(table.name.to_owned(), table.param());
        }
        let out = self.dispatch(action, &Value::Object(params));
        // A refused submit says why under the fields, as a failed one does.
        if let Outcome::Refused { reason: reason_key } = &out
            && let Some(Dialog::Form(f)) = &mut self.dialog
            && f.action == action
        {
            f.error = Some(refusal_text(reason_key).into());
        }
        // The project closed under the open dialog: nothing is left to create in.
        if matches!(out, Outcome::Refused { .. }) && !self.has_project() {
            self.dialog = None;
        }
        out
    }
}

impl Whole {
    /// A required parameter is missing: in the window the dialog opens (or says what is missing), headless the step
    /// fails.
    pub(super) fn form_missing(
        &mut self,
        spec: &'static Spec,
        p: &Map<String, Value>,
        name: &str,
    ) -> Outcome {
        match self.mode {
            Mode::Headless => failed(key!("error-missing-param"), &[name]),
            Mode::Gui if self.in_form_of(spec.action) => {
                let missing = self.missing_text(name);
                self.form_failed(spec.action, missing)
            }
            Mode::Gui => self.open_dialog(Dialog::Form(spec.dialog(p))),
        }
    }
}

impl Frame {
    /// The text of a missing parameter `name`: by its field's label when the open form has the field, else
    /// by the parameter's name.
    pub(super) fn missing_text(&self, name: &str) -> String {
        if let Some(Dialog::Form(f)) = &self.dialog
            && let Some(field) = f.fields.iter().find(|f| f.name == name)
        {
            return strings::format(key!("error-missing-field"), &[strings::text(field.label_key)]);
        }
        strings::format(key!("error-missing-param"), &[name])
    }
}

impl Whole {
    /// One command through the host with a preview (module documentation): `Session::preview_with` once, kept as the
    /// host keeps a tool's preview, then the host's commit. A refusal of the preview is the outcome's message.
    pub(super) fn host_create(&mut self, cmd: &dyn DynCommand) -> Outcome {
        self.host_create_noticed(cmd).0
    }

    /// `Whole::host_create` with the notices of the command's outcome (what it left out instead of refusing),
    /// read on its preview (Auto-fill rail's toast).
    pub(super) fn host_create_noticed(&mut self, cmd: &dyn DynCommand) -> (Outcome, Vec<String>) {
        let json = match cmd.to_json() {
            Ok(v) => v,
            Err(e) => return (super::tools::command_failed(&e, &Value::Null), Vec::new()),
        };
        let refused = || (Outcome::refused(key!("reason-no-project")), Vec::new());
        let Some(base_rev) = self.revision() else {
            return refused();
        };
        let submit = self.tool_submit();
        let Some(project) = &mut self.project else {
            return refused();
        };
        let result = project.session.preview_with(cmd, submit);
        self.count(|c| c.preview_with += 1);
        let preview = match result {
            Ok(p) => p,
            Err(e) => {
                let out = super::tools::command_failed(&e, &json);
                return (self.command_refused(&e, out), Vec::new());
            }
        };
        let notices = super::tools::notices_words(&preview.outcome().notices);
        // A tool's own kept preview (the armed Place tool's ghost) is put back: it is stale after the commit and the
        // tool computes it again, as it would without this action.
        let tool_preview = self.tools.preview.replace(PreviewState {
            base_rev,
            command: json,
            name: cmd.name().to_owned(),
            result: Ok(preview),
            derived: Default::default(),
        });
        let out = self.run_commit(cmd);
        self.tools.preview = tool_preview;
        (out, notices)
    }
}

/// Add accessory's form (`strip.add_accessory`, the schematic area's strip editor), whose Part the two helpers below
/// read.
const ADD_ACCESSORY: &str = "strip.add_accessory";

/// The kind Add accessory's form `form` has chosen (its What).
fn form_kind(form: &FormDialog) -> &str {
    (form.fields.iter())
        .find(|f| f.name == "kind")
        .map_or(ew_api::output::ACCESSORY_KINDS[0], |f| f.value.as_str())
}

/// The heading Add accessory's Part shows over its option `choice` (doc 08 §4): "Kind not said" over the first part
/// that says no kind, after those that say they are the kind chosen; `None` for every other option and form.
pub(in crate::shell) fn accessory_part_heading(
    session: &ew_api::Session,
    form: &FormDialog,
    field: &str,
    choice: &str,
) -> Option<String> {
    if (form.action, field) != (ADD_ACCESSORY, "part") {
        return None;
    }
    let first_unsaid = session
        .accessory_part_choices(form_kind(form))
        .into_iter()
        .find(|c| !c.said)?;
    (first_unsaid.value == choice).then(|| strings::text(key!("form-accessory-kind-not-said")).to_owned())
}

/// The line under Add accessory's Part where no part says it is the kind chosen (`ew_api::output::accessory_none_text`):
/// where accessory parts that say no kind are offered, to choose one under Kind not said or set its kind; else where to
/// make one, the words `strip.add_accessory` without a part is refused with.
pub(in crate::shell) fn accessory_part_note(
    session: &ew_api::Session,
    form: &FormDialog,
    field: &str,
) -> Option<String> {
    if (form.action, field) != (ADD_ACCESSORY, "part") {
        return None;
    }
    let kind = form_kind(form);
    let choices = session.accessory_part_choices(kind);
    (!choices.iter().any(|c| c.said)).then(|| {
        strings::render(&ew_api::output::accessory_none_text(
            kind,
            !choices.is_empty(),
            true,
        ))
    })
}

/// Whether a terminal of this name is the protective earth's.
pub(super) fn earth_name(name: &str) -> bool {
    ew_api::output::conductor_of_name(name).is_some_and(|(t, _)| t == ew_api::PotentialType::Pe)
}

/// Whether the names typed into Terminal…'s `form` hold a PE beside others and its kind is not the PE's already.
fn asks_for_earth(form: &FormDialog) -> bool {
    let field = |name: &str| form.fields.iter().find(|f| f.name == name);
    let names = field("from").map(|f| typed_names(&f.value)).unwrap_or_default();
    let own = field("earth").and_then(|f| Some(f.options.first()?.0.clone()));
    names.iter().any(|n| earth_name(n))
        && !names.iter().all(|n| earth_name(n))
        && field("levels").is_some_and(|f| f.value == "1")
        && own.is_some_and(|k| field("kind").is_some_and(|f| f.value != k))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refused form says what to do next for a read-only project and for no page shown, in either
    /// language.
    #[test]
    fn a_refused_form_names_the_next_step() {
        let texts = || {
            [key!("reason-read-only"), key!("reason-no-page")]
                .map(|k| strings::render(&refusal_text(&k.into())))
        };
        assert_eq!(
            texts(),
            [
                "The project is open read-only. File ▸ Save as… makes a copy that can be changed.",
                "No page is shown. Open a page, or choose another scope.",
            ]
        );
        assert!(strings::set_locale("nl"));
        assert_eq!(
            texts(),
            [
                "Het project is alleen-lezen geopend. Bestand ▸ Opslaan als… maakt een kopie die u kunt wijzigen.",
                "Er wordt geen pagina getoond. Open een pagina, of kies een ander bereik.",
            ]
        );
        assert!(strings::set_locale("en"));
    }

    /// Typing `"new"` in a form whose Location field does not offer New location must not insert a new-location code
    /// field.
    #[test]
    fn new_location_field_ignores_forms_without_a_new_location_option() {
        let mut form = FormDialog {
            action: "page.new",
            title_key: key!("enclosure-new-title"),
            ok_key: key!("enclosure-new-ok"),
            fields: vec![FormField {
                label: None,
                name: "location".into(),
                label_key: key!("form-locate-location"),
                choices: &crate::shell::choices::NONE,
                options: Vec::new(),
                value: NEW_LOCATION.to_owned(),
            }],
            error: None,
            table: None,
        };
        new_location_field(&mut form, "CAB1");
        assert!(
            !form.fields.iter().any(|f| f.name == "new_location"),
            "free-text Location must not gain a new_location field: {:?}",
            form.fields
        );
    }
}
