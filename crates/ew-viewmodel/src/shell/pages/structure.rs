// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shell actions and dialog helpers for the unified Project Structure navigator and section/page/layout attachment.
//!
//! Covers `structure.show`, `structure.more_aspects`, `structure.assign`, `structure.move_node`, `structure.merge`,
//! `structure.delete`, and `structure.move_layout`, as well as dynamic node option lists for forms.

use std::collections::BTreeSet;

use ew_api::AnyCommand;
use ew_api::output::{Id, Uuid};
use ew_api::symbols::schema::StructureNode;
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::navigators::NavKind;
use crate::shell::Frame;
use crate::shell::bulk::{bool_text_param, uint_param};
use crate::shell::creation::{
    SIGNS, aspect_sign, aspect_word, node_words, strip_sign, structure_node_options,
};
use crate::shell::forms::{FormDialog, FormField, NEW_LOCATION, new_location_field, new_location_option};
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Mode, Outcome, failed, gated, string_param};
use crate::strings;
use ew_api::commands::CreateStructureNode;
use ew_api::commands::MergeStructureNodes;
use ew_api::commands::MoveStructureNode;
use ew_api::commands::SetFields;
use ew_api::commands::{DeleteNodeMode, DeleteStructureNode, KindName};

const MERGE_ACTION: &str = "structure.merge";
const DELETE_ACTION: &str = "structure.delete";
const MOVE_LAYOUT_ACTION: &str = "structure.move_layout";

/// Returns whether a serialized `StructureAssignment` contains `target_id` in any slot.
fn assignment_has_node(assign: &impl serde::Serialize, target_id: &str) -> bool {
    let Ok(Value::Object(map)) = serde_json::to_value(assign) else {
        return false;
    };
    map.values()
        .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(target_id)))
}

/// Descendant set (including `root` itself) of a structure node in the project query.
fn subtree_ids(session: &ew_api::Session, root: Uuid) -> BTreeSet<Uuid> {
    let q = session.query();
    let mut set = BTreeSet::new();
    set.insert(root);
    let mut added = true;
    while added {
        added = false;
        for (id, node) in q.structure_nodes().iter() {
            let uuid = id.as_uuid();
            if let Some(p) = node.parent
                && set.contains(&p.as_uuid())
                && !set.contains(&uuid)
            {
                set.insert(uuid);
                added = true;
            }
        }
    }
    set
}

/// Lists `(space_uuid, space_label, location_uuid)` from the project's `LayoutSpace` records.
fn layout_spaces_of(session: &ew_api::Session) -> Vec<(Uuid, String, Option<Uuid>)> {
    session.layout_spaces()
}

impl Area<State> {
    /// Whether the Structure navigator shows secondary (unpopulated) aspects as well as Function & Location.
    pub fn structure_show_all_aspects(&self) -> bool {
        self.structure_show_all_aspects
    }

    /// `structure.show {on?}`: shows or hides the Project Structure navigator (`NavKind::Structure`).
    pub(crate) fn act_structure_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = or_return!(crate::shell::jobs::bool_param(p, "on", true));
        let mut q = Map::new();
        q.insert("kind".into(), Value::from(NavKind::Structure.word()));
        q.insert("on".into(), Value::from(on));
        let out = self.act_navigator_show(&q);
        if on && out == Outcome::Done {
            self.bring_navigator_to_front(NavKind::Structure);
        }
        out
    }

    /// `structure.more_aspects {on?}`: toggles whether secondary empty structure aspects appear in Structure.
    pub(crate) fn act_structure_more_aspects(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = or_return!(crate::shell::jobs::bool_param(
            p,
            "on",
            !self.structure_show_all_aspects
        ));
        self.structure_show_all_aspects = on;
        if let Some(nav) = self.navs.get_mut(&NavKind::Structure) {
            nav.table = None;
        }
        Outcome::Done
    }

    /// Resolves any structure node by its ID (an alias `@n` is one by now) or as a person types it, in the aspect its sign
    /// names, else in whichever aspect has it ([`Self::structure_node`] reads each), returning
    /// `(id, aspect_word, display_label)`.
    fn resolve_any_structure_node(&self, raw: &str) -> Result<(Id<StructureNode>, String, String), Outcome> {
        let project = gated(&self.project)?;
        let q = project.session.query();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(failed(key!("error-bad-param"), &["node"]));
        }
        if let Ok(id) = trimmed.parse()
            && let Some(node) = q.structure_nodes().get(id)
        {
            let aspect = aspect_word(&node.aspect);
            let label = format!("{}{}", aspect_sign(&aspect), node.code.as_str());
            return Ok((id, aspect, label));
        }
        if let Some((sign, aspect)) = SIGNS.iter().find(|(s, _)| trimmed.starts_with(s)) {
            match self.structure_node(aspect, trimmed) {
                Ok(uuid) => {
                    let label = format!("{sign}{}", trimmed.strip_prefix(sign).unwrap_or(trimmed));
                    return Ok((uuid, (*aspect).to_owned(), label));
                }
                Err(message) => return Err(Outcome::Failed { message }),
            }
        }
        let session = &project.session;
        let (mut found, mut why) = (Vec::new(), None);
        for (_, aspect) in SIGNS {
            let Ok(of) = aspect.parse() else { continue };
            match session.typed_node(of, trimmed) {
                Ok(id) => found.push((id, aspect)),
                // Of one aspect more than once: its words name each.
                Err(text) if text.key() == "typed-node-several" => why = Some(strings::render(&text)),
                Err(_) => {}
            }
        }
        match (found.as_slice(), why) {
            ([(id, aspect)], None) => {
                Ok((Id::from_uuid(*id), (*aspect).to_owned(), node_words(session, *id)))
            }
            ([], Some(message)) => Err(Outcome::Failed { message }),
            ([], None) => Err(Outcome::Failed {
                message: strings::format(key!("error-no-node"), &["structure", trimmed]),
            }),
            _ => Err(Outcome::Failed {
                message: strings::format(key!("error-node-aspects"), &[trimmed]),
            }),
        }
    }

    /// `structure.assign {target_kind, target_id?, target_ids?, aspect, node?}`: attaches one or more sections or
    /// pages to a structure node (or clears / blocks inheritance with `""` / `"__none__"`).
    pub(crate) fn act_structure_assign(&mut self, p: &Map<String, Value>) -> Outcome {
        let project = or_return!(gated(&self.project));
        let target_kind = match string_param(p, "target_kind") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["target_kind"]),
            Ok(Some(k)) if matches!(k, "page" | "section") => k,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["target_kind"]),
        };
        let aspect = match string_param(p, "aspect") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["aspect"]),
            Ok(Some(a)) if crate::shell::choices::STRUCTURE_KINDS.contains(&a) => a,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["aspect"]),
        };
        let mut raw_targets: Vec<String> = Vec::new();
        if let Ok(Some(ids)) = string_param(p, "target_ids") {
            for part in ids.split(',') {
                let t = part.trim();
                if !t.is_empty() && !raw_targets.iter().any(|x| x == t) {
                    raw_targets.push(t.to_owned());
                }
            }
        }
        if let Ok(Some(id)) = string_param(p, "target_id") {
            let t = id.trim();
            if !t.is_empty() && !raw_targets.iter().any(|x| x == t) {
                raw_targets.push(t.to_owned());
            }
        }
        if raw_targets.is_empty() {
            return failed(key!("error-missing-param"), &["target_id"]);
        }

        let q = project.session.query();
        let mut resolved_targets: Vec<Id<()>> = Vec::new();
        for raw in &raw_targets {
            if target_kind == "page" {
                let found = self
                    .page_rows()
                    .iter()
                    .find(|r| r.id.to_string().eq_ignore_ascii_case(raw) || r.folio == *raw);
                match found {
                    Some(r) if !r.generated => resolved_targets.push(Id::from_uuid(r.id)),
                    _ => return failed(key!("error-bad-param"), &["target_id"]),
                }
            } else {
                let id_opt = if let Ok(id) = raw.parse()
                    && q.sections().get(id).is_some()
                {
                    Some(id.cast())
                } else if let Ok(num) = raw.strip_prefix("s:").unwrap_or(raw).parse::<u16>() {
                    q.sections()
                        .iter()
                        .find(|(_, s)| s.number == num)
                        .map(|(id, _)| id.cast())
                } else {
                    None
                };
                match id_opt {
                    Some(id) => resolved_targets.push(id),
                    None => return failed(key!("error-bad-param"), &["target_id"]),
                }
            }
        }

        let node_raw = match string_param(p, "node") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or(""),
        };
        let value = if node_raw.is_empty() {
            Value::Null
        } else if node_raw == "__none__" || node_raw == "none" {
            if target_kind == "page" {
                Value::String("none".to_owned())
            } else {
                Value::Null
            }
        } else {
            match self.structure_node(aspect, node_raw) {
                Ok(id) => Value::String(id.to_string()),
                Err(message) => return Outcome::Failed { message },
            }
        };

        // A page stores only what differs from its section: normaliser `page_slots` drops the rest (doc 03 §5).
        self.commit_from_host(&SetFields {
            kind: if target_kind == "page" {
                KindName::Page
            } else {
                KindName::Section
            },
            targets: resolved_targets,
            path: format!("structure.{aspect}"),
            value,
            copies: Vec::new(),
        })
    }

    /// `structure.move_node {node, parent?, order?}`: re-parents and/or reorders a structure node.
    pub(crate) fn act_structure_move_node(&mut self, p: &Map<String, Value>) -> Outcome {
        let raw_node = match string_param(p, "node") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["node"]),
            Ok(Some(n)) => n,
        };
        let (node_id, aspect, _) = or_return!(self.resolve_any_structure_node(raw_node));
        let parent = match string_param(p, "parent") {
            Err(e) => return e,
            Ok(None) => None,
            Ok(Some(raw)) if raw.trim().is_empty() => None,
            Ok(Some(raw)) => match self.structure_node(&aspect, raw.trim()) {
                Ok(id) => Some(id),
                Err(message) => return Outcome::Failed { message },
            },
        };
        let order = or_return!(uint_param(p, "order"));
        self.commit_from_host(&MoveStructureNode {
            node: node_id,
            parent,
            order,
        })
    }

    /// `structure.merge {from, into?}`: merges one structure node into another of the same aspect, opening a target
    /// picker dialog in GUI mode when `into` is omitted.
    pub(crate) fn act_structure_merge(&mut self, p: &Map<String, Value>) -> Outcome {
        let raw_from = match string_param(p, "from") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["from"]),
            Ok(Some(f)) => f,
        };
        let (from_id, aspect, from_label) = or_return!(self.resolve_any_structure_node(raw_from));
        let from_uuid: Uuid = from_id.as_uuid();
        let targets = {
            let project = or_return!(gated(&self.project));
            let exclude = subtree_ids(&project.session, from_uuid);
            structure_node_options(&project.session, &aspect, &exclude, false)
        };
        let raw_into = match string_param(p, "into") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or(""),
        };
        if raw_into.is_empty() {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["into"]);
            }
            if targets.is_empty() {
                return Outcome::refused(key!("reason-structure-no-merge-target"));
            }
            if self.in_form_of(MERGE_ACTION) {
                let missing = self.missing_text("into");
                return self.form_failed(MERGE_ACTION, missing);
            }
            let default_into = targets[0].0.clone();
            let form = FormDialog {
                action: MERGE_ACTION,
                title_key: key!("dialog-structure-merge-title"),
                ok_key: key!("dialog-structure-merge-ok"),
                fields: vec![
                    FormField {
                        label: None,
                        name: "from".into(),
                        label_key: key!("field-structure-merge-from"),
                        choices: &crate::shell::choices::NONE,
                        options: vec![(from_id.to_string(), from_label)],
                        value: from_id.to_string(),
                    },
                    FormField {
                        label: None,
                        name: "into".into(),
                        label_key: key!("field-structure-merge-into"),
                        choices: &crate::shell::choices::NONE,
                        options: targets,
                        value: default_into,
                    },
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(Dialog::Form(form));
        }

        let into_id = match self.structure_node(&aspect, raw_into) {
            Ok(id) => id,
            Err(message) => return self.form_failed(MERGE_ACTION, message),
        };
        // Its card says before Apply what moves and that the node goes; Apply's toast says it was merged.
        let command = MergeStructureNodes {
            from: from_id,
            into: into_id,
            keep_alias: true,
        };
        let out = self.preview_host_card_as(
            &command,
            key!("reason-move-preview"),
            crate::shell::CardOrigin::Bulk {
                rows: Vec::new(),
                lead: None,
                made: None,
                title: None,
            },
        );
        if out == Outcome::Done {
            let page_rows = self.page_rows().to_vec();
            let frame: &mut Frame = self;
            if let (Some(card), Some(project)) = (frame.property_grid.card.as_mut(), &frame.project) {
                let into_label = node_words(&project.session, into_id.as_uuid());
                let rows = match (&card.preview.result, aspect.parse::<ew_api::Aspect>()) {
                    (Ok(preview), Ok(of)) => {
                        let nodes = (from_label.as_str(), into_id.as_uuid());
                        merge_preview_details(&project.session, preview, &page_rows, of, nodes)
                    }
                    _ => Vec::new(),
                };
                let lead = strings::keyed(
                    key!("preview-merge-lead"),
                    vec![from_label.as_str().into(), into_label.as_str().into()],
                );
                card.origin = crate::shell::CardOrigin::Bulk {
                    rows,
                    lead: Some(lead),
                    made: None,
                    title: None,
                };
            }
        }
        self.form_done(MERGE_ACTION, out)
    }

    /// `structure.delete {node, resolution?, target?, delete_children?}`: deletes a structure node cleanly or opens an
    /// impact dialog asking whether to reassign or clear references.
    pub(crate) fn act_structure_delete(&mut self, p: &Map<String, Value>) -> Outcome {
        let raw_node = match string_param(p, "node") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["node"]),
            Ok(Some(n)) => n,
        };
        let (node_id, aspect, node_label) = or_return!(self.resolve_any_structure_node(raw_node));
        let node_uuid: Uuid = node_id.as_uuid();
        let node_text = node_id.to_string();
        let (children_count, ref_count, has_layout, targets) = {
            let project = or_return!(gated(&self.project));
            let q = project.session.query();
            let typed_id = node_id;
            let children_count = q
                .structure_nodes()
                .iter()
                .filter(|(_, n)| n.parent == Some(typed_id))
                .count();
            let ref_count = q
                .sections()
                .iter()
                .filter(|(_, s)| assignment_has_node(&s.structure, &node_text))
                .count()
                + q.pages()
                    .iter()
                    .filter(|(_, pg)| assignment_has_node(&pg.structure, &node_text))
                    .count()
                + q.devices()
                    .iter()
                    .filter(|(_, d)| assignment_has_node(&d.structure, &node_text))
                    .count()
                + q.structure_boxes()
                    .iter()
                    .filter(|(_, b)| assignment_has_node(&b.assigns, &node_text))
                    .count()
                + q.external_refs()
                    .iter()
                    .filter(|(_, e)| e.location == Some(typed_id))
                    .count();
            let has_layout = layout_spaces_of(&project.session)
                .iter()
                .any(|(_, _, loc)| *loc == Some(node_uuid));
            let exclude = subtree_ids(&project.session, node_uuid);
            let targets = structure_node_options(&project.session, &aspect, &exclude, false);
            (children_count, ref_count, has_layout, targets)
        };

        let raw_resolution = match string_param(p, "resolution") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or(""),
        };
        if raw_resolution.is_empty() {
            let unused = children_count == 0 && ref_count == 0 && !has_layout;
            if self.mode == Mode::Headless && !unused {
                return failed(key!("error-missing-param"), &["resolution"]);
            }
            if self.mode == Mode::Gui && !self.in_form_of(DELETE_ACTION) {
                let impact = if unused {
                    strings::format(key!("dialog-structure-delete-unused"), &[&node_label])
                } else {
                    let layout_n = usize::from(has_layout);
                    strings::format(
                        key!("dialog-structure-delete-impact"),
                        &[
                            &node_label,
                            &ref_count.to_string(),
                            &children_count.to_string(),
                            &layout_n.to_string(),
                        ],
                    )
                };
                let mut res_options = Vec::new();
                if unused {
                    res_options.push((
                        "fail_if_used".to_owned(),
                        strings::text(key!("choice-structure-delete-fail-if-used")).to_owned(),
                    ));
                }
                if !targets.is_empty() {
                    res_options.push((
                        "reassign_to".to_owned(),
                        strings::text(key!("choice-structure-delete-reassign-to")).to_owned(),
                    ));
                }
                if !has_layout {
                    res_options.push((
                        "clear_references".to_owned(),
                        strings::text(key!("choice-structure-delete-clear-references")).to_owned(),
                    ));
                }
                if res_options.is_empty() {
                    res_options.push((
                        "fail_if_used".to_owned(),
                        strings::text(key!("choice-structure-delete-fail-if-used")).to_owned(),
                    ));
                }
                let default_res = if unused {
                    "fail_if_used"
                } else if has_layout && !targets.is_empty() {
                    "reassign_to"
                } else if !has_layout {
                    "clear_references"
                } else {
                    "fail_if_used"
                };
                let default_target = targets.first().map(|(id, _)| id.clone()).unwrap_or_default();
                let mut target_opts = vec![(
                    String::new(),
                    strings::text(key!("choice-structure-none")).to_owned(),
                )];
                target_opts.extend(targets);
                let form = FormDialog {
                    action: DELETE_ACTION,
                    title_key: key!("dialog-structure-delete-title"),
                    ok_key: key!("dialog-structure-delete-ok"),
                    fields: vec![
                        FormField {
                            label: None,
                            name: "node".into(),
                            label_key: key!("field-structure-delete-node"),
                            choices: &crate::shell::choices::NONE,
                            options: vec![(node_text.clone(), impact)],
                            value: node_text,
                        },
                        FormField {
                            label: None,
                            name: "resolution".into(),
                            label_key: key!("field-structure-delete-resolution"),
                            choices: &crate::shell::choices::NONE,
                            options: res_options,
                            value: default_res.to_owned(),
                        },
                        FormField {
                            label: None,
                            name: "target".into(),
                            label_key: key!("field-structure-delete-target"),
                            choices: &crate::shell::choices::NONE,
                            options: target_opts,
                            value: default_target,
                        },
                        FormField {
                            label: None,
                            name: "delete_children".into(),
                            label_key: key!("field-structure-delete-children"),
                            choices: &crate::shell::choices::BOOL,
                            options: Vec::new(),
                            value: "false".to_owned(),
                        },
                    ],
                    error: None,
                    table: None,
                };
                return self.open_dialog(Dialog::Form(form));
            }
        }

        let resolution = if raw_resolution.is_empty() {
            "fail_if_used"
        } else {
            raw_resolution
        };
        let mode = match resolution {
            "fail_if_used" => DeleteNodeMode::FailIfUsed,
            "reassign_to" => {
                let raw_target = match string_param(p, "target") {
                    Err(e) => return e,
                    Ok(Some(t)) if !t.trim().is_empty() => t.trim(),
                    _ => return self.form_missing_key(DELETE_ACTION, "target"),
                };
                let target_id = match self.structure_node(&aspect, raw_target) {
                    Ok(id) => id,
                    Err(message) => return self.form_failed(DELETE_ACTION, message),
                };
                DeleteNodeMode::ReassignTo(target_id)
            }
            "clear_references" => {
                let delete_children = or_return!(bool_text_param(p, "delete_children", false));
                DeleteNodeMode::ClearReferences { delete_children }
            }
            _ => return failed(key!("error-bad-param"), &["resolution"]),
        };
        let out = self.commit_from_host(&DeleteStructureNode { node: node_id, mode });
        self.form_done(DELETE_ACTION, out)
    }

    /// `structure.move_layout {space?, location?, new_location?}` (Move layout to another location…): moves a panel
    /// `LayoutSpace` to another `Location` node, one without a layout of its own, through its card: what moves, and
    /// what prints otherwise. In the window without `location` a form asks for it, the space filled in (without
    /// `space` the shown layout page's, else the first); its last choice New location makes the node with the code
    /// typed under the old one's parent, and Apply folds the two steps into one. A function named for the location is
    /// refused in words.
    pub(crate) fn act_structure_move_layout(&mut self, p: &Map<String, Value>) -> Outcome {
        let raw_space = match string_param(p, "space") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or("").to_owned(),
        };
        let raw_location = match string_param(p, "location") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or("").to_owned(),
        };
        let new_code = match string_param(p, "new_location") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).filter(|c| !c.is_empty()).map(str::to_owned),
        };
        let shown = self
            .focused_page_id()
            .and_then(|page| self.page_layout_space(page));
        let (spaces, free) = {
            let project = or_return!(gated(&self.project));
            let spaces = layout_spaces_of(&project.session);
            // The locations without a layout: the space's own holds it already.
            let used: BTreeSet<Uuid> = spaces.iter().filter_map(|(_, _, loc)| *loc).collect();
            let free = structure_node_options(&project.session, "location", &used, false);
            (spaces, free)
        };
        let space_uuid = if raw_space.is_empty() {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["space"]);
            }
            match shown.or_else(|| spaces.first().map(|(id, _, _)| *id)) {
                Some(id) => id,
                None => return Outcome::refused(key!("reason-no-layout-space")),
            }
        } else {
            match raw_space.parse() {
                Ok(u) => u,
                Err(_) => return failed(key!("error-bad-param"), &["space"]),
            }
        };
        let Some((_, space_label, old_loc)) = spaces.iter().find(|(id, _, _)| *id == space_uuid).cloned()
        else {
            return failed(key!("error-bad-param"), &["space"]);
        };
        if raw_location.is_empty() && new_code.is_none() {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["location"]);
            }
            if self.in_form_of(MOVE_LAYOUT_ACTION) {
                let missing = self.missing_text("location");
                return self.form_failed(MOVE_LAYOUT_ACTION, missing);
            }
            let options: Vec<(String, String)> = (free.into_iter())
                .chain(std::iter::once(new_location_option()))
                .collect();
            let mut form = FormDialog {
                action: MOVE_LAYOUT_ACTION,
                title_key: key!("dialog-structure-move-layout-title"),
                ok_key: key!("dialog-structure-move-layout-ok"),
                fields: vec![
                    FormField {
                        label: None,
                        name: "space".into(),
                        label_key: key!("field-structure-layout-space"),
                        choices: &crate::shell::choices::NONE,
                        options: spaces
                            .iter()
                            .map(|(id, label, _)| (id.to_string(), label.clone()))
                            .collect(),
                        value: space_uuid.to_string(),
                    },
                    FormField {
                        label: None,
                        name: "location".into(),
                        label_key: key!("field-structure-layout-location"),
                        choices: &crate::shell::choices::NONE,
                        value: options[0].0.clone(),
                        options,
                    },
                ],
                error: None,
                table: None,
            };
            new_location_field(&mut form, &self.proposed_location_code());
            return self.open_dialog(Dialog::Form(form));
        }
        // The location: a node of the project, else the code of the one to make, below the old one's parent.
        let parent = (self.project.as_ref()).and_then(|p| {
            let q = p.session.query();
            q.structure_nodes().get(Id::from_uuid(old_loc?))?.parent
        });
        let target = if raw_location.is_empty() || raw_location == NEW_LOCATION {
            let Some(code) = new_code else {
                let message = strings::text(key!("reason-enclosure-new-location")).to_owned();
                return self.form_failed(MOVE_LAYOUT_ACTION, message);
            };
            match strip_sign("location", &code) {
                Ok(code) if code.is_empty() => {
                    let message = strings::text(key!("reason-enclosure-new-location")).to_owned();
                    return self.form_failed(MOVE_LAYOUT_ACTION, message);
                }
                Ok(code) => (self.location_below(parent.map(|n| n.as_uuid()), &code)).ok_or(code),
                Err(message) => return self.form_failed(MOVE_LAYOUT_ACTION, message),
            }
        } else {
            match self.structure_node("location", &raw_location) {
                Ok(id) => Ok(id),
                Err(message) => {
                    // A function where a location belongs: said as such, not as a wrong sign.
                    let function = self.structure_node("function", &raw_location).ok();
                    let message = match (function, &self.project) {
                        (Some(f), Some(project)) => strings::format(
                            key!("error-move-layout-function"),
                            &[&node_words(&project.session, f.as_uuid())],
                        ),
                        _ => message,
                    };
                    return self.form_failed(MOVE_LAYOUT_ACTION, message);
                }
            }
        };
        // A new location: made under the old one's parent, its own undo step until Apply folds the move into it.
        let (loc_id, made) = match target {
            Ok(id) => (id, None),
            Err(code) => {
                let before: BTreeSet<Uuid> = {
                    let project = or_return!(gated(&self.project));
                    let q = project.session.query();
                    q.structure_nodes().iter().map(|(id, _)| id.as_uuid()).collect()
                };
                let command = AnyCommand::named::<CreateStructureNode>(
                    json!({"aspect": "location", "code": code, "parent": parent.map(|n| n.to_string())}),
                );
                let out = self.commit_from_host(&command);
                if out != Outcome::Done {
                    return self.form_done(MOVE_LAYOUT_ACTION, out);
                }
                let node = self.project.as_ref().and_then(|p| {
                    let q = p.session.query();
                    let new = q
                        .structure_nodes()
                        .iter()
                        .find(|(id, _)| !before.contains(&id.as_uuid()));
                    new.map(|(id, _)| id)
                });
                let (Some(node), Some(rev)) = (node, self.revision()) else {
                    return self.form_done(MOVE_LAYOUT_ACTION, Outcome::refused(key!("reason-no-project")));
                };
                (node, Some((node.as_uuid(), rev)))
            }
        };
        let (from_label, target_label) = {
            let project = or_return!(gated(&self.project));
            let words = |id: Option<Uuid>| id.map(|id| node_words(&project.session, id)).unwrap_or_default();
            (words(old_loc), words(Some(loc_id.as_uuid())))
        };
        let command = ew_api::commands::MoveLayoutSpace {
            space: Id::from_uuid(space_uuid),
            location: loc_id,
        };
        let out = self.preview_host_card_as(
            &command,
            key!("reason-move-preview"),
            crate::shell::CardOrigin::Bulk {
                rows: Vec::new(),
                lead: None,
                made,
                title: None,
            },
        );
        if out != Outcome::Done {
            // A refused move takes back the location made for it.
            if made.is_some() {
                let _ = run_handler!(self, "edit.undo", &Map::new());
            }
            return self.form_done(MOVE_LAYOUT_ACTION, out);
        }
        let page_rows = self.page_rows().to_vec();
        let frame: &mut Frame = self;
        if let Some(card) = frame.property_grid.card.as_mut() {
            let (total_devices, rows) = match (&card.preview.result, &frame.project) {
                (Ok(preview), Some(project)) if !preview.diff().changes.is_empty() => {
                    let moved = MovedNodes {
                        from: old_loc,
                        from_label: &from_label,
                        to_label: &target_label,
                    };
                    move_layout_preview_details(&project.session, preview, &page_rows, &moved)
                }
                _ => (0, Vec::new()),
            };
            let lead = strings::counted(
                crate::count_key!("preview-move-layout-lead"),
                total_devices,
                vec![space_label.as_str().into(), target_label.as_str().into()],
            );
            card.origin = crate::shell::CardOrigin::Bulk {
                rows,
                lead: Some(lead),
                made,
                title: None,
            };
        }
        self.form_done(MOVE_LAYOUT_ACTION, out)
    }

    /// The layout space of the panel layout page `page`: the one of the location it stands in; `None` for another
    /// page or a location without a layout.
    pub(crate) fn page_layout_space(&self, page: Uuid) -> Option<Uuid> {
        let row = self.page_rows().iter().find(|r| r.id == page)?;
        if row.kind != ew_api::PageType::PanelLayout {
            return None;
        }
        let session = &self.project.as_ref()?.session;
        let location = session.page_structure(page).0?;
        layout_space_at(session, location)
    }

    fn form_missing_key(&mut self, action: &'static str, name: &str) -> Outcome {
        if self.mode == Mode::Gui && self.in_form_of(action) {
            let missing = self.missing_text(name);
            self.form_failed(action, missing)
        } else {
            failed(key!("error-missing-param"), &[name])
        }
    }
}

/// The location a layout leaves and the one it goes to, as Move layout's card names them.
struct MovedNodes<'a> {
    /// The location it leaves.
    from: Option<Uuid>,
    /// Its words (`+CAB1`).
    from_label: &'a str,
    /// The location it goes to, in words.
    to_label: &'a str,
}

/// The layout space of the location node `location`; `None` for a location without a layout.
pub(in crate::shell) fn layout_space_at(session: &ew_api::Session, location: Uuid) -> Option<Uuid> {
    (layout_spaces_of(session).into_iter())
        .find(|(_, _, loc)| *loc == Some(location))
        .map(|(id, _, _)| id)
}

/// The count of the devices `layout.space.move` moves and the preview's lines, both read from the preview: what it
/// moves ([`moved_notices`]), every device whose location changes with them, placed on the layout or not
/// ([`ew_api::Session::preview_devices_moved`]), so the lead's count is the number of tags the Devices line names; then
/// What prints otherwise: the pages whose title block prints the new location, the devices whose tag prints it where
/// it prints its location, and the old location left without devices or pages.
fn move_layout_preview_details(
    session: &ew_api::Session,
    preview: &ew_api::Preview,
    page_rows: &[ew_api::output::PageRow],
    moved: &MovedNodes<'_>,
) -> (usize, Vec<crate::preview::PreviewNotice>) {
    let devices = session.preview_devices_moved(preview, ew_api::Aspect::Location);
    let mut rows = moved_notices(session, preview, page_rows, devices.clone());
    let pages = session.preview_pages_moved(preview, ew_api::Aspect::Location);
    let pages: Vec<(usize, &ew_api::output::PageRow)> = page_rows
        .iter()
        .enumerate()
        .filter(|(_, r)| pages.contains(&r.id))
        .collect();
    let mut prints = Vec::new();
    if !pages.is_empty() {
        prints.push(strings::counted(
            crate::count_key!("preview-move-layout-prints-pages"),
            pages.len(),
            vec![folio_spans(&pages).into(), moved.to_label.into()],
        ));
    }
    if !devices.is_empty() {
        prints.push(strings::counted(
            crate::count_key!("preview-move-layout-prints-devices"),
            devices.len(),
            vec![
                crate::preview::shortened(&devices, 2).into(),
                moved.to_label.into(),
            ],
        ));
    }
    if let Some(from) = moved.from
        && !session.preview_location_holds(preview, from)
    {
        prints.push(strings::keyed(
            key!("preview-move-layout-left"),
            vec![moved.from_label.into()],
        ));
    }
    if !prints.is_empty() {
        rows.push(crate::preview::PreviewNotice::line(strings::keyed(
            key!("preview-move-layout-prints"),
            Vec::new(),
        )));
        rows.extend(prints.into_iter().map(|words| crate::preview::PreviewNotice {
            under: true,
            ..crate::preview::PreviewNotice::line(words)
        }));
    }
    (devices.len(), rows)
}

/// Merge into…'s lines, read from its preview: what it moves ([`moved_notices`]) with the devices whose node of
/// `aspect` changes, the child nodes and the layout it gives the node `into`, the command's notices (the estimated
/// lengths it moves), then that the node merged (in words, `from`) is deleted.
fn merge_preview_details(
    session: &ew_api::Session,
    preview: &ew_api::Preview,
    page_rows: &[ew_api::output::PageRow],
    aspect: ew_api::Aspect,
    (from, into): (&str, Uuid),
) -> Vec<crate::preview::PreviewNotice> {
    let devices = session.preview_devices_moved(preview, aspect);
    let mut rows = moved_notices(session, preview, page_rows, devices);
    let entities = session.preview_entities(preview);
    // A merged node's children move under the node merged into; that node itself changes too (its aliases).
    for (kind, label) in [
        ("structure_node", key!("preview-merge-nodes")),
        ("layout_space", key!("preview-merge-layouts")),
    ] {
        let items: Vec<String> = entities
            .iter()
            .filter(|e| e.kind == kind && e.change == "changed" && e.id != into)
            .map(|e| e.label.clone())
            .collect();
        if !items.is_empty() {
            rows.push(crate::preview::PreviewNotice::list(
                strings::keyed(label, Vec::new()),
                items,
            ));
        }
    }
    // What the command moves beyond its records (the estimated lengths) stands with the rest, before the closing line.
    rows.extend(crate::shell::tools::preview_notices(&preview.outcome().notices));
    rows.push(crate::preview::PreviewNotice::line(strings::keyed(
        key!("preview-merge-deleted"),
        vec![from.into()],
    )));
    rows
}

/// The folios of `pages`, each with its place among the page rows, a run of pages that follow each other there as one
/// span (`901–913`).
fn folio_spans(pages: &[(usize, &ew_api::output::PageRow)]) -> String {
    let mut spans: Vec<(String, String)> = Vec::new();
    let mut last: Option<usize> = None;
    for &(at, r) in pages {
        match spans.last_mut() {
            Some(span) if last.is_some_and(|l| l + 1 == at) => span.1.clone_from(&r.folio),
            _ => spans.push((r.folio.clone(), r.folio.clone())),
        }
        last = Some(at);
    }
    (spans.into_iter())
        .map(|(a, b)| if a == b { a } else { format!("{a}\u{2013}{b}") })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a structure step moves, read from its preview's records: the sections, pages and structure boxes it gives
/// another node, and `devices` (their tags), one list each, none for an empty one.
fn moved_notices(
    session: &ew_api::Session,
    preview: &ew_api::Preview,
    page_rows: &[ew_api::output::PageRow],
    devices: Vec<String>,
) -> Vec<crate::preview::PreviewNotice> {
    let entities = session.preview_entities(preview);
    let q = session.query();
    let notice = |label: crate::strings::Key<'static>, items: Vec<String>| {
        crate::preview::PreviewNotice::list(strings::keyed(label, Vec::new()), items)
    };
    let mut rows = Vec::new();

    let section_entities: std::collections::BTreeMap<Uuid, &str> = entities
        .iter()
        .filter(|e| e.kind == "section")
        .map(|e| (e.id, e.label.as_str()))
        .collect();
    if !section_entities.is_empty() {
        let mut sections: Vec<(u16, String)> = q
            .sections()
            .iter()
            .filter_map(|(id, s)| {
                let label = section_entities.get(&id.as_uuid())?;
                let text = if label.is_empty() || *label == "section" {
                    s.number.to_string()
                } else {
                    format!("{} {label}", s.number)
                };
                Some((s.number, text))
            })
            .collect();
        sections.sort_by_key(|(n, _)| *n);
        let list: Vec<String> = sections.into_iter().map(|(_, t)| t).collect();
        if !list.is_empty() {
            rows.push(notice(key!("preview-move-layout-sections"), list));
        }
    }

    let page_ids: BTreeSet<Uuid> = entities
        .iter()
        .filter(|e| e.kind == "page")
        .map(|e| e.id)
        .collect();
    if !page_ids.is_empty() {
        let folios: Vec<String> = page_rows
            .iter()
            .filter(|r| page_ids.contains(&r.id))
            .map(|r| r.folio.clone())
            .collect();
        if !folios.is_empty() {
            rows.push(notice(key!("preview-move-layout-pages"), folios));
        }
    }

    let box_entities: std::collections::BTreeMap<Uuid, &str> = entities
        .iter()
        .filter(|e| e.kind == "structure_box")
        .map(|e| (e.id, e.label.as_str()))
        .collect();
    if !box_entities.is_empty() {
        let mut boxes: Vec<String> = Vec::new();
        for (id, b) in q.structure_boxes().iter() {
            let Some(label) = box_entities.get(&id.as_uuid()) else {
                continue;
            };
            let folio = page_rows
                .iter()
                .find(|r| r.id == b.page.as_uuid())
                .map(|r| r.folio.as_str())
                .unwrap_or("");
            // A box that has neither a label nor a page to name it by is not listed: the entity's own fallback is its
            // kind's identifier, which no person reads.
            let desc = match (folio.is_empty(), label.is_empty() || *label == "structure_box") {
                (false, false) => format!("{folio} ({label})"),
                (false, true) => folio.to_owned(),
                (true, false) => (*label).to_owned(),
                (true, true) => continue,
            };
            boxes.push(desc);
        }
        if !boxes.is_empty() {
            rows.push(notice(key!("preview-move-layout-boxes"), boxes));
        }
    }

    if !devices.is_empty() {
        rows.push(notice(key!("preview-move-layout-devices"), devices));
    }
    rows
}
