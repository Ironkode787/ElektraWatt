// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The title-block paths a cell shows, each with its label and where its value is written, and the people of a project
//! the title block can print (ADR-0035 amendment 5, decision 6, test 5): the one list that Title block fields… and Edit
//! frame read and that the project's Properties sheet reads for its rows of people. What the forms do with it, their
//! actions, is pages'.

use serde_json::Value;

use crate::key;
use crate::properties::{PropRow, PropertySheet, RowAction, RowValue};
use crate::strings::Key;

/// Where a title-block path's value is written.
#[derive(Clone, Copy)]
pub(in crate::shell) enum Source {
    /// A multi-language member of the page.
    PageText(&'static str),
    /// The page's description: its override when it has one, else the project's description.
    Description,
    /// A multi-language member of the project row.
    ProjectText(&'static str),
    /// An identifier member of the project row; empty removes it.
    ProjectIdent(&'static str),
    /// A date member of the project row, shown and typed in the project's date format; empty removes it.
    ProjectDate(&'static str),
    /// The project's edited date: set when the project is saved with changes, so a line over the fields, not a field.
    Edited,
    /// The name of the first party of a role (its serde word); a party of that role is added for a new name.
    Party(&'static str),
    /// The open revision's label, or a new revision's when the project has none.
    RevisionLabel,
    /// The name of the party the current revision names as its author; an open revision that names none
    /// takes the party of the role `author`, named as typed (`revision.set_author`, a second step).
    RevisionAuthor,
    /// The name of the party the current revision names as its checker; only while it names one (the checker is
    /// set when the revision is approved, Check ▸ Revision ▸ Approve).
    RevisionChecker,
    /// The project's company notice (`project.company.set { notice }`).
    ProjectNotice,
    /// A value the program derives or another place sets (the folio, the supply, the revision's date): a cell shows
    /// it, Title block fields… does not write it.
    Derived,
}

/// The title-block paths a cell shows (the Shows chooser of Edit frame, doc 09 §3.9) and the form edits, each with its
/// label and its source (doc 09 §2.6's paths): the one list. Its group is its path's scope (pages' `shows_group`).
pub(in crate::shell) const FIELDS: &[(&str, Key<'static>, Source)] = &[
    ("project.supply", key!("field-word-supply"), Source::Derived),
    ("project.notice", key!("shows-notice"), Source::ProjectNotice),
    ("page.folio", key!("field-word-number"), Source::Derived),
    ("page.prev", key!("shows-previous"), Source::Derived),
    ("page.next", key!("shows-next"), Source::Derived),
    ("page.function", key!("shows-function"), Source::Derived),
    ("page.location", key!("shows-location"), Source::Derived),
    ("page.scale", key!("field-word-scale"), Source::Derived),
    ("page.last_changed_in", key!("shows-changed-in"), Source::Derived),
    ("doc.page_index", key!("field-word-position"), Source::Derived),
    ("doc.page_count", key!("shows-page-count"), Source::Derived),
    ("revision.current.date", key!("field-word-date"), Source::Derived),
    ("revision.current.state", key!("shows-state"), Source::Derived),
    ("page.title", key!("column-title"), Source::PageText("title")),
    (
        "page.description",
        key!("field-word-description"),
        Source::Description,
    ),
    (
        "project.description",
        key!("titleblock-project-description"),
        Source::ProjectText("master.description"),
    ),
    (
        "project.long_description",
        key!("field-word-long-description"),
        Source::ProjectText("master.long_description"),
    ),
    (
        "project.document_title",
        key!("field-word-document-title"),
        Source::ProjectText("master.document_title"),
    ),
    (
        "project.reference",
        key!("field-word-project-ref"),
        Source::ProjectIdent("master.project_ref"),
    ),
    (
        "project.drawing_id",
        key!("field-word-drawing-id"),
        Source::ProjectIdent("master.drawing_id"),
    ),
    (
        "project.object",
        key!("field-word-object-id"),
        Source::ProjectIdent("master.object_id"),
    ),
    (
        "project.created",
        key!("field-word-created"),
        Source::ProjectDate("master.created"),
    ),
    ("project.edited", key!("field-word-edited"), Source::Edited),
    (
        "party.customer.name",
        key!("choice-customer"),
        Source::Party("customer"),
    ),
    (
        "party.end_user.name",
        key!("choice-end-user"),
        Source::Party("end_user"),
    ),
    (
        "party.panel_builder.name",
        key!("choice-panel-builder"),
        Source::Party("panel_builder"),
    ),
    (
        "party.author.name",
        key!("props-designer"),
        Source::Party("author"),
    ),
    (
        "party.checker.name",
        key!("choice-checker"),
        Source::Party("checker"),
    ),
    (
        "party.engineer.name",
        key!("choice-engineer"),
        Source::Party("engineer"),
    ),
    (
        "revision.current.label",
        key!("titleblock-revision"),
        Source::RevisionLabel,
    ),
    (
        "revision.current.author.name",
        key!("titleblock-author"),
        Source::RevisionAuthor,
    ),
    (
        "revision.current.checker.name",
        key!("titleblock-checked"),
        Source::RevisionChecker,
    ),
];

/// The people of a project the title block can print, in the order of [`FIELDS`]: each party role (its serde word) with
/// its label, named as the cell that prints it (Author), else by its role (Checker, Customer…).
pub(in crate::shell) fn people() -> impl Iterator<Item = (&'static str, Key<'static>)> {
    FIELDS.iter().filter_map(|(_, label, source)| match source {
        Source::Party(role) => Some((*role, *label)),
        _ => None,
    })
}

/// The row key of a person of the project's Properties (`project/people.<role>`).
pub(in crate::shell) const PEOPLE: &str = "project/people.";

/// The project's sheet gets one plain row per person the title block can print (Designer, Checker, Customer…),
/// typed as a name, which the project's face puts under People and dates; the list of parties, with addresses and
/// personal data, waits under More (no raw JSON box stands where a person looks for the designer). Where a row
/// stands is the plan's (`crate::properties::plan`), so its category is none of its own.
pub(in crate::shell) fn people_in_rows(sheet: &mut PropertySheet) {
    for section in sheet.sections.iter_mut().filter(|s| s.kind == "project") {
        let Some(list) = section.rows.iter().find(|r| r.path == "parties").cloned() else {
            continue;
        };
        let parties = match &list.value {
            RowValue::One { json, .. } => json.as_array().cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let at = section.rows.iter().position(|r| r.path == "parties").unwrap_or(0);
        let rows: Vec<PropRow> = people()
            .map(|(role, label)| {
                let name = parties
                    .iter()
                    .find(|p| p["role"] == role)
                    .map(|p| match &p["name"] {
                        Value::String(s) => s.clone(),
                        Value::Object(m) => m.values().find_map(Value::as_str).unwrap_or_default().to_owned(),
                        _ => String::new(),
                    })
                    .unwrap_or_default();
                PropRow {
                    key: format!("{PEOPLE}{role}"),
                    path: format!("people.{role}"),
                    category: crate::properties::Category::Other,
                    depth: 0,
                    ty: crate::properties::FieldType::Text,
                    value: RowValue::One {
                        json: Value::String(name.clone()),
                        text: name,
                    },
                    actions: vec![RowAction::Edit],
                    // Typed here, though the list's own row names Title block fields… for its parties.
                    route: crate::properties::EditRoute::FieldsSet {
                        kind: "project".to_owned(),
                        path: "parties".to_owned(),
                    },
                    identifier: false,
                    source: None,
                    named_reference: false,
                    label: ew_api::Text::from(label).into(),
                    ..list.clone()
                }
            })
            .collect();
        section.rows.splice(at..at, rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EW-CORE-028 names the empty cells of a title page as Title block fields… names its fields, and that form can fill
    /// each of them: its fix opens it.
    #[test]
    fn the_title_page_s_empty_cells_are_fields_of_the_form_under_the_form_s_names() {
        for (path, word) in ew_api::checks::rules::page::TITLE_PAGE_FIELDS {
            let (_, label, source) = (FIELDS.iter().find(|(p, _, _)| p == path))
                .unwrap_or_else(|| panic!("{path} is a field of the form"));
            assert!(
                !matches!(source, Source::Derived | Source::Edited),
                "{path} is typed"
            );
            for tag in crate::strings::shipped_tags() {
                let said = (crate::strings::shipped_texts(label.as_str()).into_iter())
                    .find_map(|(t, text)| (t == tag).then_some(text));
                assert_eq!(
                    Some(ew_api::checks::messages::text(&word(), tag).as_str()),
                    said,
                    "{path} in {tag}"
                );
            }
        }
    }
}
