// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Title block fields… (`page.title_block`): every field the focused page's title block prints from the
//! project's data, in one form, written where its value comes from in one undo step: the page's title and description,
//! the project's master data, its parties' names, the open revision's label and the names of the parties the current
//! revision names as author and checker. A project without a revision gets one with the label typed
//! (`revision.create`, a second step); an open revision without an author gets one (`revision.set_author`). What a title block prints as fixed text of its form is not
//! a field: an imported QElectroTech template's own texts stay as the form holds them. Nor is the project's edited
//! date, which the save sets: the form says it in a line over the fields.

use ew_api::AnyCommand;
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::title_block_paths::{FIELDS, PEOPLE, Source, people};
use crate::shell::whole::Area;
use crate::shell::{Dialog, FormDialog, FormField, Outcome, failed, string_param};
use crate::strings::{self, Key};
use ew_api::DynCommand;
use ew_api::commands::Command as _;
use ew_api::commands::CreateRevision;
use ew_api::commands::SetCompany;
use ew_api::commands::SetManyFields;
use ew_api::commands::SetRevisionAuthor;
use ew_api::commands::{KindName, SetFields};
use ew_api::output::{Id, Uuid};
use ew_api::symbols::schema::PartyRole;

/// The form's action.
const TITLE_BLOCK: &str = "page.title_block";

/// The party role an open revision without an author takes for the author's name typed in the form.
const AUTHOR_ROLE: &str = "author";

/// The group of the Shows chooser a path stands in, by its scope: Project, Page (the page and the document), Revision,
/// People.
fn shows_group(path: &str) -> Key<'static> {
    match path.split('.').next() {
        Some("page" | "doc") => key!("shows-group-page"),
        Some("revision") => key!("shows-group-revision"),
        Some("party") => key!("shows-group-people"),
        _ => key!("shows-group-project"),
    }
}

/// The parts of a person's address a cell shows, after the name: its member and its label.
const ADDRESS: &[(&str, Key<'static>)] = &[
    ("street", key!("field-word-street")),
    ("postcode", key!("field-word-postcode")),
    ("city", key!("field-word-city")),
    ("country", key!("field-word-country")),
];

/// The paths a cell's Shows offers in words, in their groups' order (Project, Page, Revision, People): each path of
/// [`FIELDS`] as "Project · Drawing number", each person's name and address parts as "People · Customer ▸ City".
pub(super) fn shows_paths() -> Vec<(String, String)> {
    let group = |path: &str| strings::text(shows_group(path));
    let mut out: Vec<(String, String)> = Vec::new();
    for g in ["project", "page", "revision"] {
        for (path, label, source) in FIELDS {
            let scope = path.split('.').next().unwrap_or_default();
            let here = scope == g || (g == "page" && scope == "doc");
            if here && !matches!(source, Source::Party(_)) {
                out.push((
                    (*path).to_owned(),
                    format!("{} \u{b7} {}", group(path), strings::text(*label)),
                ));
            }
        }
    }
    for (role, label) in people() {
        let path = format!("party.{role}.name");
        let who = strings::text(label);
        out.push((
            path.clone(),
            format!(
                "{} \u{b7} {who} \u{25b8} {}",
                group(&path),
                strings::text(key!("shows-name"))
            ),
        ));
        for (part, part_label) in ADDRESS {
            let path = format!("party.{role}.address.{part}");
            out.push((
                path.clone(),
                format!(
                    "{} \u{b7} {who} \u{25b8} {}",
                    group(&path),
                    strings::text(*part_label)
                ),
            ));
        }
    }
    out
}

/// Gives the first party of `role` (its serde word) the name `text`; a party of that role is added for a new name.
fn name_party(parties: &mut Vec<Value>, role: &str, text: String) {
    match parties.iter_mut().find(|party| party["role"] == role) {
        Some(party) => party["name"] = Value::String(text),
        None if text.is_empty() => {}
        None => parties.push(json!({"role": role, "name": text})),
    }
}

impl Area<State> {
    /// A name typed into a person's row: the party of that role named so, in one `fields.set` of the parties.
    pub(in crate::shell) fn commit_person(&mut self, key: &str, text: &str) -> Option<Outcome> {
        let role = key.strip_prefix(PEOPLE)?;
        let project = self.project.as_ref()?;
        let q = project.session.query();
        let record = q.project();
        let Ok(Value::Array(mut parties)) = serde_json::to_value(&record.parties) else {
            return Some(failed(key!("error-bad-param"), &["parties"]));
        };
        let id = record.id.as_uuid();
        name_party(&mut parties, role, text.trim().to_owned());
        let cmd = edit(KindName::Project, id, "parties", Value::Array(parties));
        let out = self.run_commit(&cmd);
        match &out {
            Outcome::Failed { message } => self.error_under_row(key.to_owned(), message.clone()),
            _ => {
                self.property_grid.edit = None;
                self.property_grid.error = None;
            }
        }
        Some(out)
    }
}

/// One edit of `fields.set_many`.
fn edit(kind: KindName, target: Uuid, path: &str, value: Value) -> SetFields {
    SetFields {
        kind,
        targets: vec![Id::from_uuid(target)],
        path: path.to_owned(),
        value,
        copies: Vec::new(),
    }
}

impl Area<State> {
    /// Whether this session may name a revision's author (`revision.set_author` is a person's step at the window).
    fn may_set_author(&self) -> bool {
        let origin = self.origin();
        self.project
            .as_ref()
            .is_some_and(|p| p.session.may_run(SetRevisionAuthor::NAME, &origin))
    }

    /// The form's fields for the focused page: the editable paths its title block prints, in its order, with their text;
    /// the revision label only while it can be written (an open revision, or none yet); the fields of the project's own
    /// it prints by their names, the page's first (doc 09 §2.10). `None` without a page.
    fn title_block_fields(&self) -> Option<(Uuid, ew_api::output::TitleBlockFacts, Vec<FormField>)> {
        let page = self.focused_page_id()?;
        let facts = self.project.as_ref()?.session.title_block_facts(page)?;
        let own_field = |path: &str| {
            let own = facts.own_fields.iter().find(|o| o.path == path)?;
            let text = facts
                .fields
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.clone());
            Some((
                own.page,
                FormField {
                    label: Some(strings::render(&ew_api::Text::bare(ew_api::TextArg::Ml(
                        own.label.clone(),
                    )))),
                    name: path.to_owned().into(),
                    label_key: key!("titleblock-own-field"),
                    choices: &crate::shell::choices::NONE,
                    options: Vec::new(),
                    value: text.unwrap_or_default(),
                },
            ))
        };
        // A divider's and a generated page's title block has no page field of its own.
        let own_pages = facts
            .own_fields
            .iter()
            .filter(|o| o.page && facts.section.is_none() && !facts.generated)
            .filter_map(|o| own_field(&o.path).map(|(_, f)| f));
        let rest = facts.fields.iter().filter_map(|(path, text)| {
            if let Some((page, field)) = own_field(path) {
                return (!page).then_some(field);
            }
            let (name, label_key, source) = FIELDS.iter().find(|(p, _, _)| p == path)?;
            let writable = match source {
                Source::PageText(_) if facts.generated => false,
                Source::PageText(member) if facts.section.is_some() => *member == "title",
                Source::RevisionLabel => facts.open_revision.is_some() || !facts.has_revisions,
                // A released revision's author is history: its party's name only, while it names one. An open
                // revision without one gets it by `revision.set_author`, which only a person at the window runs: a
                // session that may not leaves the field out and says so under the form (`form_foot`), so Apply
                // never applies half.
                Source::RevisionAuthor => {
                    facts.revision_author.is_some()
                        || (facts.open_revision.is_some() && self.may_set_author())
                }
                Source::RevisionChecker => facts.revision_checker.is_some(),
                Source::Edited | Source::Derived => false,
                _ => true,
            };
            let value = match (source, &facts.section) {
                (Source::PageText("title"), Some((_, sec_title))) => sec_title.clone(),
                _ => text.clone(),
            };
            writable.then(|| FormField {
                label: None,
                name: (*name).into(),
                label_key: *label_key,
                choices: &crate::shell::choices::NONE,
                options: Vec::new(),
                value,
            })
        });
        let fields: Vec<FormField> = own_pages.chain(rest).collect();
        Some((page, facts, fields))
    }

    /// The Title block fields form's line over its fields: that the texts a template writes itself stay as
    /// it holds them.
    pub(crate) fn title_block_notes(&self) -> Vec<String> {
        let Some((_, facts, _)) = self.title_block_fields() else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        if facts.fixed_texts {
            notes.push(strings::text(key!("titleblock-note-fixed")).to_owned());
        }
        // The edited date the title block prints, which the save sets.
        let edited = FIELDS
            .iter()
            .find(|(_, _, s)| matches!(s, Source::Edited))
            .and_then(|(path, label, _)| {
                facts
                    .fields
                    .iter()
                    .find(|(p, _)| p == path)
                    .map(|(_, t)| (label, t))
            });
        if let Some((label, text)) = edited {
            notes.push(match text.as_str() {
                "" => strings::format(key!("titleblock-note-edited-none"), &[strings::text(*label)]),
                date => strings::format(key!("titleblock-note-edited"), &[strings::text(*label), date]),
            });
        }
        notes
    }

    /// The line under field `field` of the open form `form`: Terminal…'s Part replaced by a choice of Kind or Levels
    /// (schematic's `terminal_part_note`), a cable part's word that no gland is proposed for it (schematic's
    /// `cable_part_note`), the locations with an enclosure where Create enclosure has none chosen, the form's own
    /// ([`FormDialog::note`]), what Add sensors… adds under its Sensor part, Add accessory's Part where no part
    /// says it is the kind chosen, New page's place
    /// under its folio ([`Frame::new_page_place`](crate::shell::Frame::new_page_place)), and the Title
    /// block fields form's rule of the revision label before Apply (a "B" must not be refused
    /// only after Apply): the project's form by the next free label, and where the form is set.
    pub fn form_note(&self, form: &FormDialog, field: &str) -> Option<String> {
        if form.action == "tool.place_terminal"
            && field == "part"
            && let Some(note) = self.terminal_part_note()
        {
            return Some(note.to_owned());
        }
        // A cable part that no gland can be proposed for, where it is chosen.
        if field == "part"
            && let Some(note) = self.cable_part_note(form)
        {
            return Some(note);
        }
        // Why a new cable is proposed the size it is.
        if field == "type"
            && let Some(note) = self.cable_size_note(form)
        {
            return Some(note);
        }
        // A list the set already has, under the field that chooses it, before what the choice is for.
        if matches!(
            (form.action, field),
            ("report_block.new", "kind") | ("page.new", "type")
        ) && let Some(note) = (form.fields.iter())
            .find(|f| f.name == field)
            .and_then(|f| self.report_had_note(&f.value))
        {
            return Some(note);
        }
        // Report block…, which Open consumables opens too: the set has no such list to open yet.
        if (form.action, field) == ("report_block.new", "kind") {
            let kind = form.fields.iter().find(|f| f.name == field)?;
            let words = strings::in_sentence(&crate::shell::creation::report_kind_words(&kind.value));
            return Some(strings::format(key!("form-report-none"), &[&words]));
        }
        // Create enclosure without a location, where several have an enclosure: which to choose from.
        if (form.action, field) == ("layout.enclosure_new", "location")
            && (form.fields.iter()).any(|f| f.name == field && f.value.is_empty())
            && let Some(session) = self.project_session()
        {
            let laid = session.layout_spaces();
            let codes: Vec<String> = (session.layout_locations().into_iter())
                .filter(|(id, _)| {
                    !session.is_supply_location(*id) && laid.iter().any(|(_, _, at)| *at == Some(*id))
                })
                .map(|(_, code)| code)
                .collect();
            if codes.len() > 1 {
                return Some(strings::format(
                    key!("form-enclosure-location-several"),
                    &[&codes.join(", ")],
                ));
            }
        }
        if let Some(note) = form.note(field) {
            return Some(note.to_owned());
        }
        // Add sensors…' Sensor part: what the form adds.
        if form.action == crate::shell::creation::ADD_SENSORS.action && field == "part" {
            return self.sensor_adds_note(form);
        }
        // Add accessory's Part where no part says it is the kind chosen: where to make one.
        if let Some(note) =
            (self.project_session()).and_then(|s| crate::shell::forms::accessory_part_note(s, form, field))
        {
            return Some(note);
        }
        if form.action == "page.new" && field == "folio" {
            return self.new_page_place(form);
        }
        if form.action != TITLE_BLOCK {
            return None;
        }
        let (_, facts, _) = self.title_block_fields()?;
        // A field of the project's own: whose value it is.
        let own = facts.own_fields.iter().find(|o| o.path == field).map(|o| {
            strings::text(if o.page {
                key!("titleblock-own-page")
            } else {
                key!("titleblock-own-project")
            })
            .to_owned()
        });
        // Which cell of the sheet prints the field (so that a person can tell which field feeds which cell).
        let cell = facts
            .cells
            .iter()
            .find(|(p, _)| p == field)
            .map(|(_, label)| strings::format(key!("titleblock-prints-in"), &[label]));
        let revision = (field == "revision.current.label")
            .then_some(facts.revision_next)
            .flatten()
            .map(|next| {
                strings::format(
                    key!("titleblock-revision-note"),
                    &[
                        &next,
                        strings::text(key!("action-props-project")),
                        strings::text(key!("field-word-revision-label")),
                    ],
                )
            });
        let notes: Vec<String> = own.into_iter().chain(cell).chain(revision).collect();
        (!notes.is_empty()).then(|| notes.join(" "))
    }

    /// The line at the foot of the open form `form`, under its last field: the Title block fields form's word on
    /// Checked where the page's title block prints a Checked cell that the current revision fills from no checker
    /// yet, so the field is not in the form (the line must not stand first, over fields that
    /// have no Checked). `None` for another form.
    pub fn form_foot(&self, form: &FormDialog) -> Option<String> {
        if form.action == "page.fit_grid" {
            return self.grid_fit_foot(form);
        }
        if let Some(foot) = crate::shell::supply_rows::foot(form) {
            return Some(foot.to_owned());
        }
        if form.action == "cp.rename" {
            return Some(strings::text(key!("props-cp-rename-hint")).to_owned());
        }
        if form.action != TITLE_BLOCK {
            return None;
        }
        let (_, facts, _) = self.title_block_fields()?;
        let prints = |p: &str| facts.fields.iter().any(|(path, _)| path == p);
        let checker =
            (prints("revision.current.checker.name") && facts.revision_checker.is_none()).then(|| {
                strings::format(
                    key!("titleblock-note-checked"),
                    &[
                        strings::text(key!("action-revision-approve")),
                        strings::text(key!("menu-check")),
                    ],
                )
            });
        // The author this session may not set, said before Apply rather than refused after a half-applied one.
        let author = (prints("revision.current.author.name")
            && facts.revision_author.is_none()
            && facts.open_revision.is_some()
            && !self.may_set_author())
        .then(|| strings::text(key!("titleblock-note-author-person")).to_owned());
        let notes: Vec<String> = author.into_iter().chain(checker).collect();
        (!notes.is_empty()).then(|| notes.join(" "))
    }

    /// `page.title_block {<path>: text, …}` (Page ▸ Title block fields…): without a field the window opens the
    /// form of the focused page's title-block fields; its Apply (or the parameters) writes each changed field where its
    /// value comes from in one `fields.set_many`, and a revision label typed in a project without a revision makes
    /// one (`revision.create`). In the form a field left empty clears it; given as parameters, a field not named
    /// keeps its value. A title block that prints no field of the project's data is refused in words.
    ///
    /// `page` names another page by its record: that page is shown first, as a finding about it opens its form.
    pub(crate) fn act_page_title_block(&mut self, p: &Map<String, Value>) -> Outcome {
        if p.contains_key("page") {
            let page = match self.record_param(p, "page") {
                Ok(page) => page,
                Err(refused) => return refused,
            };
            let Some(at) = self.page_rows().iter().position(|r| r.id == page) else {
                return Outcome::refused(key!("reason-no-page"));
            };
            if self.focused_page_id() != Some(page) {
                let out = self.walk(at);
                if out != Outcome::Done {
                    return out;
                }
            }
        }
        let Some((page, facts, fields)) = self.title_block_fields() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        if fields.is_empty() {
            return Outcome::refused(key!("reason-titleblock-fixed"));
        }
        let in_form = self.in_form_of(TITLE_BLOCK);
        let named = fields.iter().any(|f| p.contains_key(f.name.as_ref()));
        if !in_form && !named {
            return self.open_dialog(Dialog::Form(FormDialog {
                action: TITLE_BLOCK,
                title_key: key!("titleblock-title"),
                ok_key: key!("dialog-apply"),
                fields,
                error: None,
                table: None,
            }));
        }
        let project = facts.project;
        let mut parties = facts.parties.as_array().cloned().unwrap_or_default();
        let mut parties_changed = false;
        let mut edits = Vec::new();
        let mut new_revision = None;
        let mut new_author = None;
        let mut new_notice = None;
        let mut name_party = |role: &str, text: String| name_party(&mut parties, role, text);
        // The values of the fields of the project's own, each list written whole (doc 09 §2.10).
        let (mut page_props, mut project_props) = (facts.page_props.clone(), facts.project_props.clone());
        let (mut page_props_changed, mut project_props_changed) = (false, false);
        for f in &fields {
            let text = match string_param(p, &f.name) {
                Err(e) => return e,
                Ok(Some(t)) => t.trim().to_owned(),
                Ok(None) if in_form => String::new(),
                Ok(None) => continue,
            };
            if text == f.value {
                continue;
            }
            if let Some(own) = facts.own_fields.iter().find(|o| o.path == f.name) {
                let (list, changed) = if own.page {
                    (&mut page_props, &mut page_props_changed)
                } else {
                    (&mut project_props, &mut project_props_changed)
                };
                *list =
                    ew_api::output::typed_own_values(list, &own.key, &text, Some(strings::rule_language()));
                *changed = true;
                continue;
            }
            let Some((_, _, source)) = FIELDS.iter().find(|(p, _, _)| *p == f.name) else {
                continue;
            };
            let or_null = |t: &str| {
                if t.is_empty() {
                    Value::Null
                } else {
                    Value::String(t.to_owned())
                }
            };
            // A text of several languages keeps the others: the typed text writes the one its field opens on
            // (`Session::typed_value`, FT-2515).
            let typed = |kind: &str, target: Uuid, path: &str, text: &str| match self.project_session() {
                Some(session) => session.typed_value(kind, path, target, &Value::String(text.to_owned())),
                None => Value::String(text.to_owned()),
            };
            match *source {
                Source::PageText(member) => {
                    if let Some((sec_id, _)) = facts.section {
                        if member == "title" {
                            let value = typed("section", sec_id, "title", &text);
                            edits.push(edit(KindName::Section, sec_id, "title", value));
                        }
                    } else {
                        edits.push(edit(
                            KindName::Page,
                            page,
                            member,
                            typed("page", page, member, &text),
                        ));
                    }
                }
                Source::Description if facts.description_overridden => {
                    edits.push(edit(KindName::Page, page, "description_override", or_null(&text)));
                }
                Source::Description => {
                    let value = typed("project", project, "master.description", &text);
                    edits.push(edit(KindName::Project, project, "master.description", value));
                }
                Source::ProjectText(member) => {
                    edits.push(edit(
                        KindName::Project,
                        project,
                        member,
                        typed("project", project, member, &text),
                    ));
                }
                Source::ProjectIdent(member) => {
                    edits.push(edit(KindName::Project, project, member, or_null(&text)))
                }
                // Typed in the project's date format, stored ISO.
                Source::ProjectDate(member) if text.is_empty() => {
                    edits.push(edit(KindName::Project, project, member, Value::Null));
                }
                Source::ProjectDate(member) => {
                    let format = self.date_format();
                    let Ok(date) = format.parse(&text) else {
                        let message = strings::format(
                            key!("error-titleblock-date"),
                            &[strings::text(f.label_key), &format.example()],
                        );
                        return self.form_failed(TITLE_BLOCK, message);
                    };
                    edits.push(edit(
                        KindName::Project,
                        project,
                        member,
                        Value::String(date.to_string()),
                    ));
                }
                Source::Party(role) => {
                    parties_changed = true;
                    name_party(role, text);
                }
                Source::RevisionAuthor | Source::RevisionChecker => {
                    let named = match *source {
                        Source::RevisionAuthor => facts.revision_author.as_deref(),
                        _ => facts.revision_checker.as_deref(),
                    };
                    parties_changed = true;
                    match (named, facts.open_revision) {
                        (Some(role), _) => name_party(role, text),
                        (None, Some(rev)) if !text.is_empty() => {
                            name_party(AUTHOR_ROLE, text);
                            new_author = Some(rev);
                        }
                        _ => {}
                    }
                }
                Source::ProjectNotice => {
                    new_notice = Some(text);
                }
                // Not a field of the form: the save sets it, or the program derives it.
                Source::Edited | Source::Derived => {}
                Source::RevisionLabel if text.is_empty() => {
                    return self.form_failed(
                        TITLE_BLOCK,
                        strings::text(key!("error-titleblock-revision")).to_owned(),
                    );
                }
                Source::RevisionLabel => match facts.open_revision {
                    Some(rev) => edits.push(edit(KindName::Revision, rev, "label", Value::String(text))),
                    None => new_revision = Some(text),
                },
            }
        }
        if parties_changed {
            edits.push(edit(KindName::Project, project, "parties", Value::Array(parties)));
        }
        if page_props_changed {
            edits.push(edit(KindName::Page, page, "user_props", json!(page_props)));
        }
        if project_props_changed {
            edits.push(edit(
                KindName::Project,
                project,
                "user_props",
                json!(project_props),
            ));
        }
        let mut committed = false;
        if !edits.is_empty() {
            let cmd = SetManyFields {
                edits,
                copies: Vec::new(),
            };
            let before = self.revision();
            match self.run_commit(&cmd) {
                Outcome::Done => committed = self.revision() != before,
                Outcome::Failed { message } => return self.form_failed(TITLE_BLOCK, message),
                other => return other,
            }
        }
        let mut steps: Vec<Box<dyn DynCommand>> = Vec::new();
        if let Some(notice) = new_notice {
            let notice_val = self.merge_project_notice_value(&notice);
            steps.push(Box::new(AnyCommand::named::<SetCompany>(
                json!({ "notice": notice_val }),
            )));
        }
        if let Some(label) = new_revision {
            steps.push(Box::new(AnyCommand::named::<CreateRevision>(
                json!({ "label": label }),
            )));
        }
        if let Some(rev) = new_author {
            steps.push(Box::new(SetRevisionAuthor {
                revision: Id::from_uuid(rev),
                role: PartyRole::Author,
            }));
        }
        for cmd in steps {
            let mark = self.step_mark();
            let before = self.revision();
            match self.run_commit(cmd.as_ref()) {
                Outcome::Done => {
                    if self.revision() != before {
                        if committed {
                            self.fold_since(&mark);
                        }
                        committed = true;
                    }
                }
                Outcome::Failed { message } => {
                    if committed {
                        let _ = self.dispatch("edit.undo", &json!({}));
                    }
                    return self.form_failed(TITLE_BLOCK, message);
                }
                other => return other,
            }
        }
        if in_form {
            self.dialog = None;
        }
        Outcome::Done
    }

    /// Merges a source-language `project.notice` edit into the existing `ew.company.notice` `MlText` JSON so other
    /// translations survive; returns `Value::String("")` when cleared so `project.company.set` removes the member.
    fn merge_project_notice_value(&self, notice: &str) -> Value {
        let Some(project) = self.project.as_ref() else {
            return Value::String(notice.to_owned());
        };
        let q = project.session.query();
        let prj = q.project();
        let source = prj.languages.as_ref().map(|l| l.source.as_str().to_owned());
        let existing = prj.extra.get("ew.company").and_then(|c| c.get("notice")).cloned();
        drop(q);
        match (existing, source) {
            // The one rule of a text typed through a one-language field (FT-2515).
            (Some(Value::Object(map)), source) => {
                let base = ew_api::output::table_edit::MemberBase {
                    language: ew_api::output::table_edit::opened_language(&map, source.as_deref()),
                    value: Some(Value::Object(map)),
                };
                let typed = Value::String(notice.to_owned());
                match ew_api::output::table_edit::compose_leaf("", "", &base, &typed, true) {
                    Some(Value::Null) | None => Value::String(String::new()),
                    Some(value) => value,
                }
            }
            (_, Some(lang)) if !notice.is_empty() => {
                let mut map = Map::new();
                map.insert(lang, Value::String(notice.to_owned()));
                Value::Object(map)
            }
            _ => Value::String(notice.to_owned()),
        }
    }
}
