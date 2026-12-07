// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shell actions and dialog helpers for the unified Project Structure navigator and section/page/layout attachment.
//!
//! Covers `structure.show`, `structure.more_aspects`, `structure.assign`, `structure.move_node`, `structure.merge`,
//! `structure.delete`, and `structure.move_layout`, as well as dynamic node option lists for forms.

use std::collections::BTreeSet;

use ew_api::AnyCommand;
use ew_api::output::Uuid;
use serde_json::{Map, Value, json};

use super::bulk::{bool_text_param, uint_param};
use super::creation::SIGNS;
use super::forms::{FormDialog, FormField};
use super::{Dialog, Mode, Outcome, ShellModel, failed, gated, string_param};
use crate::key;
use crate::navigators::NavKind;
use crate::strings;

const MERGE_ACTION: &str = "structure.merge";
const DELETE_ACTION: &str = "structure.delete";
const MOVE_LAYOUT_ACTION: &str = "structure.move_layout";

/// Aspect sign for an aspect word (`function` -> `"="`, `location` -> `"+"`, etc.).
pub(super) fn aspect_sign(aspect: &str) -> &'static str {
    SIGNS.iter().find(|(_, a)| *a == aspect).map_or("", |(s, _)| *s)
}

/// Canonical aspect word for a serialized `StructureNode.aspect` (`Open<Aspect>`).
pub(super) fn aspect_word(aspect: &impl serde::Serialize) -> String {
    serde_json::to_value(aspect)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Extracts the node UUID string from a `StructureAssignment` JSON value for `aspect`, ignoring `"none"`.
pub(super) fn slot_node_uuid(assign: &impl serde::Serialize, aspect: &str) -> Option<String> {
    serde_json::to_value(assign)
        .ok()?
        .get(aspect)?
        .as_str()
        .filter(|s| *s != "none" && !s.is_empty())
        .map(str::to_owned)
}

/// Returns whether a serialized `StructureAssignment` contains `target_id` in any slot.
fn assignment_has_node(assign: &impl serde::Serialize, target_id: &str) -> bool {
    let Ok(Value::Object(map)) = serde_json::to_value(assign) else {
        return false;
    };
    map.values()
        .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(target_id)))
}

/// Option pairs `(value, label)` for the structure nodes of `aspect` (its word: `function`, `location` …) in `session`,
/// in the one order of the structure (`Session::structure_nodes`, the Project structure panel's), each labelled with its
/// full designation and description, so duplicate leaf codes under different parents stay distinguishable. With
/// `use_designation_as_value` a node whose code no other node of the aspect has takes its sign and code (`=P01`) as the
/// value, else its ID.
pub(super) fn structure_node_options(
    session: &ew_api::Session,
    aspect: &str,
    exclude: &BTreeSet<Uuid>,
    use_designation_as_value: bool,
) -> Vec<(String, String)> {
    let Ok(of) = aspect.parse::<ew_api::Aspect>() else {
        return Vec::new();
    };
    let sign = aspect_sign(aspect);
    let codes: std::collections::BTreeMap<Uuid, String> = session
        .query()
        .structure_nodes()
        .iter()
        .map(|(id, n)| (id.as_uuid(), n.code.as_str().to_owned()))
        .collect();
    let code = |id: Uuid| codes.get(&id).cloned().unwrap_or_default();
    let nodes = session.structure_nodes(of);
    nodes
        .iter()
        .filter(|n| !exclude.contains(&n.id))
        .map(|n| {
            let label = if n.description.is_empty() {
                n.designation.clone()
            } else {
                format!("{} — {}", n.designation, n.description)
            };
            let own = code(n.id);
            let value = if use_designation_as_value && nodes.iter().filter(|m| code(m.id) == own).count() == 1
            {
                format!("{sign}{own}")
            } else {
                n.id.to_string()
            };
            (value, label)
        })
        .collect()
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

impl ShellModel {
    /// Whether the Structure navigator shows secondary (unpopulated) aspects as well as Function & Location.
    pub fn structure_show_all_aspects(&self) -> bool {
        self.structure_show_all_aspects
    }

    /// `structure.show {on?}`: shows or hides the Project Structure navigator (`NavKind::Structure`).
    pub(crate) fn act_structure_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = or_return!(super::jobs::bool_param(p, "on", true));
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
        let on = or_return!(super::jobs::bool_param(p, "on", !self.structure_show_all_aspects));
        self.structure_show_all_aspects = on;
        if let Some(nav) = self.navs.get_mut(&NavKind::Structure) {
            nav.table = None;
        }
        Outcome::Done
    }

    /// Resolves any structure node by UUID text, alias, or unique designation across all aspects, returning
    /// `(uuid_string, aspect_word, display_label)`.
    fn resolve_any_structure_node(&self, raw: &str) -> Result<(String, String, String), Outcome> {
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
            return Ok((id.as_uuid().to_string(), aspect, label));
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
        let mut matches = Vec::new();
        for (id, node) in q.structure_nodes().iter() {
            if node.code.as_str() == trimmed {
                let aspect = aspect_word(&node.aspect);
                let label = format!("{}{}", aspect_sign(&aspect), node.code.as_str());
                matches.push((id.as_uuid().to_string(), aspect, label));
            }
        }
        match matches.len() {
            1 => Ok(matches.into_iter().next().expect("single match")),
            _ => Err(Outcome::Failed {
                message: strings::format(key!("error-no-node"), &["structure", trimmed]),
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
            Ok(Some(a)) if super::choices::STRUCTURE_KINDS.contains(&a) => a,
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
        let mut resolved_targets = Vec::new();
        for raw in &raw_targets {
            if target_kind == "page" {
                let found = self
                    .page_rows()
                    .iter()
                    .find(|r| r.id.to_string().eq_ignore_ascii_case(raw) || r.folio == *raw);
                match found {
                    Some(r) if !r.generated => resolved_targets.push(r.id.to_string()),
                    _ => return failed(key!("error-bad-param"), &["target_id"]),
                }
            } else {
                let id_opt = if let Ok(id) = raw.parse()
                    && q.sections().get(id).is_some()
                {
                    Some(id.as_uuid().to_string())
                } else if let Ok(num) = raw.strip_prefix("s:").unwrap_or(raw).parse::<u16>() {
                    q.sections()
                        .iter()
                        .find(|(_, s)| s.number == num)
                        .map(|(id, _)| id.as_uuid().to_string())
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
                Ok(id) => Value::String(id),
                Err(message) => return Outcome::Failed { message },
            }
        };

        // A page stores only what differs from its section: normaliser `page_slots` drops the rest (doc 03 §5).
        self.commit_from_host(&AnyCommand {
            name: "fields.set".into(),
            params: json!({
                "kind": target_kind,
                "targets": resolved_targets,
                "path": format!("structure.{aspect}"),
                "value": value,
            }),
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
        let parent_val = match string_param(p, "parent") {
            Err(e) => return e,
            Ok(None) => Value::Null,
            Ok(Some(raw)) if raw.trim().is_empty() => Value::Null,
            Ok(Some(raw)) => match self.structure_node(&aspect, raw.trim()) {
                Ok(id) => Value::String(id),
                Err(message) => return Outcome::Failed { message },
            },
        };
        let order = or_return!(uint_param(p, "order"));
        let mut params = Map::new();
        params.insert("node".into(), Value::String(node_id));
        params.insert("parent".into(), parent_val);
        if let Some(order) = order {
            params.insert("order".into(), Value::from(order));
        }
        self.commit_from_host(&AnyCommand {
            name: "structure.move_node".into(),
            params: Value::Object(params),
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
        let from_uuid: Uuid = match from_id.parse() {
            Ok(u) => u,
            Err(_) => return failed(key!("error-bad-param"), &["from"]),
        };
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
                return self.form_failed(MERGE_ACTION, self.missing_text("into"));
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
                        choices: &super::choices::NONE,
                        options: vec![(from_id.clone(), from_label)],
                        value: from_id,
                    },
                    FormField {
                        label: None,
                        name: "into".into(),
                        label_key: key!("field-structure-merge-into"),
                        choices: &super::choices::NONE,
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
        let out = self.commit_from_host(&AnyCommand {
            name: "structure.merge_nodes".into(),
            params: json!({
                "from": from_id,
                "into": into_id,
            }),
        });
        if out == Outcome::Done
            && let Some(project) = &self.project
        {
            let target_label = into_id
                .parse()
                .ok()
                .and_then(|id| {
                    project
                        .session
                        .query()
                        .structure_nodes()
                        .get(id)
                        .map(|n| format!("{}{}", aspect_sign(&aspect), n.code.as_str()))
                })
                .unwrap_or_else(|| into_id.clone());
            self.notify(
                strings::format(key!("toast-structure-merged"), &[&from_label, &target_label]),
                true,
            );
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
        let node_uuid: Uuid = match node_id.parse() {
            Ok(u) => u,
            Err(_) => return failed(key!("error-bad-param"), &["node"]),
        };
        let (children_count, ref_count, has_layout, targets) = {
            let project = or_return!(gated(&self.project));
            let q = project.session.query();
            let typed_id = match node_id.parse() {
                Ok(id) => id,
                Err(_) => return failed(key!("error-bad-param"), &["node"]),
            };
            let children_count = q
                .structure_nodes()
                .iter()
                .filter(|(_, n)| n.parent == Some(typed_id))
                .count();
            let ref_count = q
                .sections()
                .iter()
                .filter(|(_, s)| assignment_has_node(&s.structure, &node_id))
                .count()
                + q.pages()
                    .iter()
                    .filter(|(_, pg)| assignment_has_node(&pg.structure, &node_id))
                    .count()
                + q.devices()
                    .iter()
                    .filter(|(_, d)| assignment_has_node(&d.structure, &node_id))
                    .count()
                + q.structure_boxes()
                    .iter()
                    .filter(|(_, b)| assignment_has_node(&b.assigns, &node_id))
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
                            choices: &super::choices::NONE,
                            options: vec![(node_id.clone(), impact)],
                            value: node_id,
                        },
                        FormField {
                            label: None,
                            name: "resolution".into(),
                            label_key: key!("field-structure-delete-resolution"),
                            choices: &super::choices::NONE,
                            options: res_options,
                            value: default_res.to_owned(),
                        },
                        FormField {
                            label: None,
                            name: "target".into(),
                            label_key: key!("field-structure-delete-target"),
                            choices: &super::choices::NONE,
                            options: target_opts,
                            value: default_target,
                        },
                        FormField {
                            label: None,
                            name: "delete_children".into(),
                            label_key: key!("field-structure-delete-children"),
                            choices: &super::choices::BOOL,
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
        let mode_json = match resolution {
            "fail_if_used" => json!("fail_if_used"),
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
                json!({ "reassign_to": target_id })
            }
            "clear_references" => {
                let delete_children = or_return!(bool_text_param(p, "delete_children", false));
                json!({ "clear_references": { "delete_children": delete_children } })
            }
            _ => return failed(key!("error-bad-param"), &["resolution"]),
        };
        let out = self.commit_from_host(&AnyCommand {
            name: "structure.delete_node".into(),
            params: json!({
                "node": node_id,
                "mode": mode_json,
            }),
        });
        self.form_done(DELETE_ACTION, out)
    }

    /// `structure.move_layout {space, location?}`: moves a panel `LayoutSpace` to another `Location` node (enforcing
    /// the 1:1 `LayoutSpace.location` invariant).
    pub(crate) fn act_structure_move_layout(&mut self, p: &Map<String, Value>) -> Outcome {
        let raw_space = match string_param(p, "space") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["space"]),
            Ok(Some(s)) => s.trim(),
        };
        let (space_uuid, space_label, loc_options) = {
            let project = or_return!(gated(&self.project));
            let space_uuid: Uuid = match raw_space.parse() {
                Ok(u) => u,
                Err(_) => return failed(key!("error-bad-param"), &["space"]),
            };
            let spaces = layout_spaces_of(&project.session);
            let Some((_, space_label, _)) = spaces.iter().find(|(id, _, _)| *id == space_uuid).cloned()
            else {
                return failed(key!("error-bad-param"), &["space"]);
            };
            let used: BTreeSet<Uuid> = spaces
                .iter()
                .filter(|(id, _, _)| *id != space_uuid)
                .filter_map(|(_, _, loc)| *loc)
                .collect();
            let opts = structure_node_options(&project.session, "location", &used, false);
            (space_uuid, space_label, opts)
        };
        let space_id = space_uuid.to_string();
        let raw_location = match string_param(p, "location") {
            Err(e) => return e,
            Ok(v) => v.map(str::trim).unwrap_or(""),
        };
        if raw_location.is_empty() {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["location"]);
            }
            if loc_options.is_empty() {
                return Outcome::refused(key!("reason-structure-no-free-location"));
            }
            if self.in_form_of(MOVE_LAYOUT_ACTION) {
                return self.form_failed(MOVE_LAYOUT_ACTION, self.missing_text("location"));
            }
            let default_loc = loc_options[0].0.clone();
            let form = FormDialog {
                action: MOVE_LAYOUT_ACTION,
                title_key: key!("dialog-structure-move-layout-title"),
                ok_key: key!("dialog-structure-move-layout-ok"),
                fields: vec![
                    FormField {
                        label: None,
                        name: "space".into(),
                        label_key: key!("field-structure-layout-space"),
                        choices: &super::choices::NONE,
                        options: vec![(space_id.clone(), space_label)],
                        value: space_id,
                    },
                    FormField {
                        label: None,
                        name: "location".into(),
                        label_key: key!("field-structure-layout-location"),
                        choices: &super::choices::NONE,
                        options: loc_options,
                        value: default_loc,
                    },
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(Dialog::Form(form));
        }
        let loc_id = match self.structure_node("location", raw_location) {
            Ok(id) => id,
            Err(message) => return self.form_failed(MOVE_LAYOUT_ACTION, message),
        };
        let target_label = {
            let project = or_return!(gated(&self.project));
            project
                .session
                .structure_nodes(ew_api::Aspect::Location)
                .into_iter()
                .find(|n| n.id.to_string() == loc_id)
                .map(|n| n.designation)
                .unwrap_or_else(|| raw_location.to_owned())
        };
        let params = json!({
            "space": space_id,
            "location": loc_id,
        });
        let out = self.preview_host_card_as(
            "layout.space.move",
            params,
            key!("reason-move-preview"),
            crate::properties::CardOrigin::Bulk {
                rows: Vec::new(),
                lead: None,
                title: Some(key!("preview-move-layout-title")),
            },
        );
        if out == Outcome::Done {
            let page_rows = self.page_rows().to_vec();
            if let Some(card) = self.props.card.as_mut() {
                let (total_devices, rows) = match (&card.preview.result, &self.project) {
                    (Ok(preview), Some(project)) if !preview.diff().changes.is_empty() => {
                        move_layout_preview_details(&project.session, preview, space_uuid, &page_rows)
                    }
                    _ => (0, Vec::new()),
                };
                let lead = strings::format_counted(
                    crate::count_key!("preview-move-layout-lead"),
                    total_devices,
                    &[&space_label, &target_label],
                );
                card.origin = crate::properties::CardOrigin::Bulk {
                    rows,
                    lead: Some(lead),
                    title: Some(key!("preview-move-layout-title")),
                };
            }
        }
        self.form_done(MOVE_LAYOUT_ACTION, out)
    }

    fn form_missing_key(&mut self, action: &'static str, name: &str) -> Outcome {
        if self.mode == Mode::Gui && self.in_form_of(action) {
            self.form_failed(action, self.missing_text(name))
        } else {
            failed(key!("error-missing-param"), &[name])
        }
    }
}

/// Computes the total moved device count and preview notice rows for `layout.space.move`.
fn move_layout_preview_details(
    session: &ew_api::Session,
    preview: &ew_api::Preview,
    space_uuid: Uuid,
    page_rows: &[ew_api::output::PageRow],
) -> (usize, Vec<crate::preview::PreviewNotice>) {
    let entities = session.preview_entities(preview);
    let old_loc = session
        .layout_spaces()
        .into_iter()
        .find(|(id, _, _)| *id == space_uuid)
        .and_then(|(_, _, loc)| loc);
    let old_loc_desig = old_loc.and_then(|old_id| {
        session
            .structure_nodes(ew_api::Aspect::Location)
            .into_iter()
            .find(|n| n.id == old_id)
            .map(|n| n.designation)
    });
    let old_loc_str = old_loc.map(|id| id.to_string());
    let q = session.query();

    let mut moved_devs: BTreeSet<Uuid> = entities
        .iter()
        .filter(|e| e.kind == "device")
        .map(|e| e.id)
        .collect();
    if let Some(old_desig) = &old_loc_desig {
        let excluded: BTreeSet<Uuid> = q
            .devices()
            .iter()
            .filter_map(|(id, d)| {
                let raw = serde_json::to_value(&d.structure)
                    .ok()?
                    .get("location")?
                    .as_str()
                    .map(str::to_owned)?;
                (Some(raw) != old_loc_str).then_some(id.as_uuid())
            })
            .collect();
        for row in page_rows
            .iter()
            .filter(|r| r.kind == ew_api::PageType::PanelLayout)
        {
            if let Some(panel) = session.panel_tables(&row.folio)
                && panel.location == *old_desig
            {
                for pl in &panel.placements {
                    if !excluded.contains(&pl.device) {
                        moved_devs.insert(pl.device);
                    }
                }
            }
        }
    }

    let notice = |words: String| crate::preview::PreviewNotice {
        words,
        change: None,
        under: false,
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
            rows.push(notice(strings::format(
                key!("preview-move-layout-sections"),
                &[&list.join(", ")],
            )));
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
            rows.push(notice(strings::format(
                key!("preview-move-layout-pages"),
                &[&folios.join(", ")],
            )));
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
            let desc = match (folio.is_empty(), label.is_empty() || *label == "structure_box") {
                (false, false) => format!("{folio} ({label})"),
                (false, true) => folio.to_owned(),
                (true, false) => (*label).to_owned(),
                (true, true) => "structure_box".to_owned(),
            };
            boxes.push(desc);
        }
        if !boxes.is_empty() {
            rows.push(notice(strings::format(
                key!("preview-move-layout-boxes"),
                &[&boxes.join(", ")],
            )));
        }
    }

    let dev_labels: Vec<String> = entities
        .iter()
        .filter(|e| e.kind == "device" && !e.label.is_empty())
        .map(|e| e.label.clone())
        .collect();
    if !dev_labels.is_empty() {
        rows.push(notice(strings::format(
            key!("preview-move-layout-devices"),
            &[&dev_labels.join(", ")],
        )));
    }

    (moved_devs.len(), rows)
}
