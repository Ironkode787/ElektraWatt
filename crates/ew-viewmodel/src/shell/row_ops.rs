// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The navigator row operations: `cable.swap_cores` on the Cables navigator, and the
//! generic half, `navigator.delete` (Delete in a tree) and `navigator.rename` (F2 in a tree).
//!
//! - **Swap cores** (FR-CBL-016): exactly two marked core rows of one cable; one `fields.set_many` through
//!   `Session::swap_cores` that moves the core assignment of their connections, committed directly with the toast.
//! - **Delete**: one `edit.delete` of the acted rows' own records (the marked rows, else the cursor row),
//!   always previewed on the host card, which lists what the cascade removes. A row stands for its own record: a page,
//!   a device (strip, terminal, cable, station, module), a function, a representation, a connection, a conductor (a
//!   core row's second record), a defined potential, a structure node or a report block; a generated page of the
//!   Pages list stands for its report block (once for several of its pages), and a section's divider page refuses
//!   `reason-divider-delete`; a group row, an accessory, a channel, an undefined potential and the other rows refuse
//!   `reason-nav-not-deletable`.
//! - **Rename**: the authored label of a Pages row (the page title; on a generated page its report block's stored
//!   title, placeholders included) or a Potentials row (the
//!   potential's name, which defines one that has no definition), through the row's editable route (`fields.set`, the text parsed by `parse_field_input`). Without
//!   `text` it opens the row's inline editor on the current label; with `text` it commits; `cancel` closes the editor.
//!   It also takes a structure node's code (the same `fields.set` route the Properties grid edits it by) and a device's
//!   tag, whose typed text goes through the Properties Tag field's own path (the Join proposal, the Letter or Counter
//!   row with FR-NUM-029's refusal and proposal, else the frozen tag), its refusal shown under the inline field.
//!   Other rows refuse `reason-nav-not-renamable`.
//!
//! In tree mode the navigator's Delete and F2 (bound to `table.clear` and `table.edit`, which act in table mode) run
//! these actions (`Whole::shortcut_action`).

use std::sync::Arc;

use ew_api::AnyCommand;
use ew_api::commands::{CreateStructureNode, KindName, TargetRef};
use ew_api::output::{Id, InputError, NavKind, NavNode, NavRole, NavTable, PageRow, Uuid};
use serde_json::{Map, Value, json};

use super::{Mode, Outcome, failed, flag, string_param};
use crate::key;
use crate::navigators::table::row_targets;
use crate::shell::Frame;
use crate::shell::forms::{NEW_LOCATION, new_location_field, new_location_option};
use crate::shell::whole::{Whole, run_handler};
use crate::strings;
use crate::strings::Key;
use ew_api::commands::SetFields;

/// A tree row whose label is being renamed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NavRename {
    /// The navigator.
    pub kind: NavKind,
    /// The row's key.
    pub key: String,
    /// The label's text when the editor opened.
    pub text: String,
    /// The row is a device whose tag goes through the Properties Tag field's path; its refusal and proposal
    /// are `Whole::nav_rename_error`.
    pub tag: bool,
}

/// What F2 renames on a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RenameRoute {
    /// A field through `fields.set`: (record kind, field path).
    Field(&'static str, &'static str),
    /// A device's tag, through the Properties Tag field's path.
    Tag(Uuid),
}

/// The rename route of a row of navigator `kind`: a page's title or a potential definition's name, a
/// structure node's code (the route the Properties grid edits it by) or a device's tag.
fn rename_route(kind: NavKind, node: Option<&NavNode>) -> Option<RenameRoute> {
    match (kind, node.map(|n| n.role)) {
        (NavKind::Pages, _) => Some(RenameRoute::Field("page", "title")),
        (NavKind::Blocks, Some(NavRole::ReportBlock)) => Some(RenameRoute::Field("report_block", "title")),
        (NavKind::Potentials, _) => Some(RenameRoute::Field("potential_def", "name")),
        (_, Some(NavRole::StructureNode)) => Some(RenameRoute::Field("structure_node", "code")),
        (_, Some(NavRole::Device | NavRole::Strip | NavRole::Cable | NavRole::Station | NavRole::Module)) => {
            node.and_then(|n| n.records.first()).map(|d| RenameRoute::Tag(*d))
        }
        _ => None,
    }
}

/// The records a row stands for when it is deleted, as `edit.delete`'s targets; empty for a row that stands for none.
/// A defined potential's row stands for every definition the potential has (`Session::potential_definitions`).
fn delete_targets(session: Option<&ew_api::Session>, node: &NavNode) -> Vec<TargetRef> {
    if node.role == NavRole::Potential {
        let defined = node.kinds.first().is_some_and(|k| k == "potential_def");
        let Some(&id) = node.records.first().filter(|_| defined) else {
            return Vec::new();
        };
        let defs = match session {
            Some(s) => s.potential_definitions(id),
            None => vec![id],
        };
        return defs
            .into_iter()
            .map(|d| TargetRef {
                kind: KindName::PotentialDef,
                id: Id::from_uuid(d),
            })
            .collect();
    }
    let (kind, record) = match node.role {
        NavRole::Page => (KindName::Page, node.records.first()),
        NavRole::Device
        | NavRole::Strip
        | NavRole::Terminal
        | NavRole::Cable
        | NavRole::Station
        | NavRole::Module => (KindName::Device, node.records.first()),
        NavRole::Function => (KindName::Function, node.records.first()),
        NavRole::Representation => (KindName::Representation, node.records.first()),
        NavRole::Connection => (KindName::Connection, node.records.first()),
        NavRole::Conductor => (KindName::Conductor, node.records.get(1)),
        NavRole::Medium => (KindName::Medium, node.records.first()),
        NavRole::StructureNode => (KindName::StructureNode, node.records.first()),
        NavRole::ReportBlock => (KindName::ReportBlock, node.records.first()),
        _ => return Vec::new(),
    };
    record
        .map(|r| TargetRef {
            kind,
            id: Id::from_uuid(*r),
        })
        .into_iter()
        .collect()
}

/// What Delete removes for the Pages rows `rows`, each once: a drawn page itself, a generated page its report block (a
/// page of a list cannot go alone); a section's divider page refuses, as it goes with its section.
pub(super) fn page_delete_targets(rows: &[PageRow]) -> Result<Vec<TargetRef>, Outcome> {
    let mut out: Vec<TargetRef> = Vec::new();
    for r in rows {
        let target = match r.block {
            _ if r.kind == ew_api::PageType::SectionDivider => {
                return Err(Outcome::refused(key!("reason-divider-delete")));
            }
            Some(block) => TargetRef {
                kind: KindName::ReportBlock,
                id: Id::from_uuid(block),
            },
            None => TargetRef {
                kind: KindName::Page,
                id: Id::from_uuid(r.id),
            },
        };
        if !out.contains(&target) {
            out.push(target);
        }
    }
    Ok(out)
}

impl Frame {
    /// The tree row being renamed, if any.
    pub fn nav_rename(&self) -> Option<&NavRename> {
        self.rename.as_ref()
    }

    /// The acted rows of the generic navigator `kind`: the marked rows, else the cursor row; in node order.
    pub(super) fn acted_rows(&self, kind: NavKind) -> Result<(Arc<NavTable>, Vec<usize>), Outcome> {
        let nav = self
            .generic(kind)
            .ok_or_else(|| failed(key!("error-nav-closed"), &[kind.word()]))?;
        let table = Arc::clone(nav.table().ok_or(Outcome::refused(key!("reason-no-nav-row")))?);
        let mut rows: Vec<usize> = nav
            .marked()
            .iter()
            .filter_map(|k| nav.node_of(k).map(|(i, _)| i as usize))
            .collect();
        if rows.is_empty()
            && let Some((i, _)) = nav.cursor_key().and_then(|k| nav.node_of(&k))
        {
            rows.push(i as usize);
        }
        rows.sort_unstable();
        if rows.is_empty() {
            return Err(Outcome::refused(key!("reason-no-nav-row")));
        }
        Ok((table, rows))
    }

    /// The devices the Devices navigator's acted rows stand for: a device row's device, every device row under a group
    /// row (a function's or a location's, the "(none)" group too); in node order, each once.
    pub(crate) fn acted_devices(&self) -> Result<Vec<Uuid>, Outcome> {
        let (table, rows) = self.acted_rows(NavKind::Devices)?;
        let mut out: Vec<Uuid> = Vec::new();
        let mut take = |i: usize| {
            let n = &table.nodes[i];
            if n.role == NavRole::Device
                && let Some(d) = n.records.first()
                && !out.contains(d)
            {
                out.push(*d);
            }
        };
        for i in rows {
            match table.nodes[i].role {
                NavRole::Function | NavRole::Location => {
                    // The device rows of the group: its location groups' children, or its own.
                    let groups: Vec<usize> = std::iter::once(i)
                        .chain(
                            (0..table.nodes.len())
                                .filter(|&j| table.nodes[j].parent == u32::try_from(i).ok()),
                        )
                        .collect();
                    for j in 0..table.nodes.len() {
                        if groups
                            .iter()
                            .any(|g| table.nodes[j].parent == u32::try_from(*g).ok())
                        {
                            take(j);
                        }
                    }
                }
                _ => take(i),
            }
        }
        if out.is_empty() {
            return Err(Outcome::refused(key!("reason-no-device-row")));
        }
        Ok(out)
    }
}

impl Whole {
    /// `devices.set_location {location?, new_location?, selected?}` (Location… on Devices rows, Move to location… on a
    /// layout page's selection): the devices of the acted rows ([`Self::acted_devices`]), or with `selected` the devices
    /// whose placements the layout page shown has selected, get the location (its ID or `+code`), or a new one of the
    /// code `new_location` ([`Self::location_given_or_new`]), in one step, and a toast says so; their placements stay.
    /// In the window without a location a dialog asks for it, New location last in its list; it starts at the first that
    /// is no supply's, else at New location.
    pub(crate) fn act_devices_set_location(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "devices.set_location";
        let selected = match super::bulk::bool_text_param(p, "selected", false) {
            Ok(b) => b,
            Err(e) => return e,
        };
        let devices = if selected {
            let mut devices: Vec<Uuid> = Vec::new();
            for t in self.selected_things() {
                if let Some(d) = t.of.map(|d| d.as_uuid())
                    && t.kind == ew_api::output::ThingKind::Device
                    && !devices.contains(&d)
                {
                    devices.push(d);
                }
            }
            if devices.is_empty() {
                return Outcome::refused(key!("reason-no-device-row"));
            }
            devices
        } else {
            match self.acted_devices() {
                Ok(d) => d,
                Err(e) => return e,
            }
        };
        let locations = self
            .project
            .as_ref()
            .map(|p| p.session.layout_locations())
            .unwrap_or_default();
        let named = ["location", "new_location"].iter().any(|name| {
            (p.get(*name)).is_some_and(|v| !v.is_null() && v.as_str().is_none_or(|v| !v.trim().is_empty()))
        });
        if !named {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["location"]);
            }
            // Never a supply's: no device of the project stands there.
            let session = self.project.as_ref().map(|p| &p.session);
            let first = (locations.iter())
                .find(|(id, _)| !session.is_some_and(|s| s.is_supply_location(*id)))
                .map_or_else(|| NEW_LOCATION.to_owned(), |(id, _)| id.to_string());
            let options: Vec<(String, String)> = (locations.into_iter())
                .map(|(id, code)| (id.to_string(), code))
                .chain(std::iter::once(new_location_option()))
                .collect();
            let mut fields = vec![super::FormField {
                label: None,
                name: "location".into(),
                label_key: key!("form-locate-location"),
                choices: &super::choices::NONE,
                value: first,
                options,
            }];
            // The selection's devices, not the Devices list's: the form says so where it sends its fields.
            if selected {
                fields.push(super::FormField {
                    label: None,
                    name: "selected".into(),
                    label_key: key!("form-locate-location"),
                    choices: &super::choices::NONE,
                    options: Vec::new(),
                    value: "true".to_owned(),
                });
            }
            let mut form = super::FormDialog {
                action: ACTION,
                title_key: key!("devices-location-title"),
                ok_key: key!("devices-location-ok"),
                fields,
                error: None,
                table: None,
            };
            new_location_field(&mut form, "");
            return self.open_dialog(super::Dialog::Form(form));
        }
        let (location, code, made) = match self.location_given_or_new(ACTION, p) {
            Ok(found) => found,
            Err(out) => return out,
        };
        let out = self.give_location(&devices, location, made);
        if out == Outcome::Done {
            if self.in_form_of(ACTION) {
                self.dialog = None;
            }
            let text = strings::format_counted(
                crate::count_key!("toast-devices-location"),
                devices.len(),
                &[&code],
            );
            self.notify(text, true);
        }
        out
    }

    /// The location that a form or a script names, `(node, its designation, whether it was made)`: `location` (its ID or
    /// as it is typed), else a new one at the top of the code `new_location` (`location` is then the form's choice New
    /// location, or left out), made as its own undo step; a code that a location at the top has is that location. The
    /// caller folds the step into its own, or takes it back when it is refused.
    ///
    /// # Errors
    ///
    /// The refusal in words, under the fields of the form of `action`.
    pub(super) fn location_given_or_new(
        &mut self,
        action: &str,
        p: &Map<String, Value>,
    ) -> Result<(Uuid, String, bool), Outcome> {
        let given = |name| string_param(p, name).map(|v| v.map(str::trim).filter(|v| !v.is_empty()));
        let session = &super::gated(&self.project)?.session;
        let (id, made) = match given("location")?.filter(|l| *l != NEW_LOCATION) {
            Some(typed) => match session.typed_node(ew_api::Aspect::Location, typed) {
                Ok(id) => (id, false),
                Err(why) => return Err(self.form_failed(action, strings::render(&why))),
            },
            None => {
                let code =
                    match super::creation::strip_sign("location", given("new_location")?.unwrap_or_default())
                    {
                        Ok(code) if code.is_empty() => {
                            let message = strings::text(key!("reason-enclosure-new-location")).to_owned();
                            return Err(self.form_failed(action, message));
                        }
                        Ok(code) => code,
                        Err(message) => return Err(self.form_failed(action, message)),
                    };
                if let Some(id) = self.location_below(None, &code) {
                    (id.as_uuid(), false)
                } else {
                    let node = json!({"aspect": "location", "code": code});
                    let out = self.host_create(&AnyCommand::named::<CreateStructureNode>(node));
                    match self.location_below(None, &code) {
                        Some(id) if out == Outcome::Done => (id.as_uuid(), true),
                        _ => return Err(self.form_done(action, out)),
                    }
                }
            }
        };
        let locations = (self.project.as_ref()).map_or_else(Vec::new, |p| p.session.layout_locations());
        let code = locations
            .into_iter()
            .find(|(l, _)| *l == id)
            .map(|(_, code)| code);
        Ok((id, code.unwrap_or_default(), made))
    }

    /// Gives `devices` the location node `location`: one `fields.set` of `structure.location`, one undo step, the making
    /// of the location in it where it was `made` for them ([`Self::location_given_or_new`]); refused, that is taken back.
    pub(super) fn give_location(&mut self, devices: &[Uuid], location: Uuid, made: bool) -> Outcome {
        let mark = self.step_mark();
        let out = self.commit_from_host(&SetFields {
            kind: KindName::Device,
            targets: devices.iter().copied().map(Id::from_uuid).collect(),
            path: "structure.location".to_owned(),
            value: Value::String(location.to_string()),
            copies: Vec::new(),
        });
        if made && out == Outcome::Done {
            self.fold_named_newest(&mark);
        } else if made {
            let _ = run_handler!(self, "edit.undo", &Map::new());
        }
        out
    }
}

impl Frame {
    /// The context of `cable.swap_cores`: the Cables navigator is open and focused (headless: open); open but
    /// without the keyboard, the reason says to click in it.
    pub(crate) fn cables_shown(&self) -> Result<(), Key<'static>> {
        if !self.navigator_open(NavKind::Cables) {
            return Err(key!("reason-not-cables"));
        }
        if self.mode != Mode::Headless && self.focused_navigator() != Some(NavKind::Cables) {
            return Err(key!("reason-cables-unfocused"));
        }
        Ok(())
    }
}

impl Whole {
    /// `cable.swap_cores`: the two marked core rows of one cable swap their connections (FR-CBL-016).
    pub(crate) fn act_cable_swap_cores(&mut self) -> Outcome {
        if let Err(reason_key) = self.cables_shown() {
            return Outcome::Refused {
                reason: reason_key.into(),
            };
        }
        let Some(nav) = self.generic(NavKind::Cables) else {
            return failed(key!("error-nav-closed"), &[NavKind::Cables.word()]);
        };
        let Some(table) = nav.table().map(Arc::clone) else {
            return Outcome::refused(key!("reason-swap-two-cores"));
        };
        let rows: Vec<&NavNode> = nav
            .marked()
            .iter()
            .filter_map(|k| nav.node_of(k).map(|(i, _)| &table.nodes[i as usize]))
            .collect();
        let [a, b] = rows.as_slice() else {
            return Outcome::refused(key!("reason-swap-two-cores"));
        };
        let (Some(ca), Some(cb)) = (a.records.get(1), b.records.get(1)) else {
            return Outcome::refused(key!("reason-swap-two-cores"));
        };
        if a.role != NavRole::Conductor || b.role != NavRole::Conductor {
            return Outcome::refused(key!("reason-swap-two-cores"));
        }
        let cable = a
            .parent
            .and_then(|p| table.nodes.get(p as usize))
            .map(|n| n.label.clone())
            .unwrap_or_default();
        let (la, lb) = (a.label.clone(), b.label.clone());
        let project = or_return!(crate::shell::gated(&self.project));
        let cmd = match project.session.swap_cores(*ca, *cb) {
            Ok(cmd) => cmd,
            Err(reason_key) => {
                return Outcome::Refused {
                    reason: Key::run_time(reason_key).into(),
                };
            }
        };
        let outcome = self.commit_from_host(&cmd);
        if matches!(outcome, Outcome::Done) {
            self.notify(
                strings::format(key!("toast-cores-swapped"), &[&la, &lb, &cable]),
                true,
            );
        }
        outcome
    }
}

impl Whole {
    /// `navigator.delete {kind?, delete_devices?}`: one `edit.delete` of the acted rows' records, on the host card.
    /// `delete_devices` is the tick of the open card of a delete of pages, which is planned again with it.
    pub(crate) fn act_navigator_delete(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(delete_devices) = p.get("delete_devices").and_then(Value::as_bool) {
            return self.tick_page_delete(delete_devices);
        }
        let kind = or_return!(self.open_kind(p));
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let targets: Vec<TargetRef> = if kind == NavKind::Pages && self.generic(NavKind::Pages).is_none() {
            let rows = or_return!(self.marked_rows());
            or_return!(page_delete_targets(&rows))
        } else {
            let (table, rows) = or_return!(self.acted_rows(kind));
            // One structure node goes as its menu's Delete takes it: what uses it is asked about.
            if let [i] = rows[..]
                && table.nodes[i].role == NavRole::StructureNode
                && let Some(node) = table.nodes[i].records.first()
            {
                let params = Map::from_iter([("node".to_owned(), Value::String(node.to_string()))]);
                return run_handler!(self, "structure.delete", &params);
            }
            let mut targets = Vec::new();
            for i in rows {
                let node = &table.nodes[i];
                // A row of the Pages table goes by its page row: a generated page stands for its block.
                let page = (kind == NavKind::Pages && node.role == NavRole::Page)
                    .then(|| {
                        let open = node.open.as_ref()?;
                        self.page_rows().iter().find(|r| r.id == open.page).cloned()
                    })
                    .flatten();
                let found = match page {
                    Some(row) => or_return!(page_delete_targets(&[row])),
                    None => delete_targets(self.project_session(), node),
                };
                if found.is_empty() {
                    return Outcome::refused(key!("reason-nav-not-deletable"));
                }
                for t in found {
                    if !targets.contains(&t) {
                        targets.push(t);
                    }
                }
            }
            targets
        };
        let outcome = self.preview_delete(targets, false);
        if outcome == Outcome::Done && self.as_built_pages(kind) {
            self.navigator.asked = Some(self.navigator.choice());
        }
        outcome
    }
}

impl Whole {
    /// `navigator.rename {kind?, row?, text?, cancel?}`: opens the label editor of `row` (else the cursor row), commits
    /// `text` to the row's route, or (`cancel`) closes the editor.
    pub(crate) fn act_navigator_rename(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.open_kind(p));
        if flag(p, "cancel") {
            let row = or_return!(string_param(p, "row"));
            let key = row
                .map(str::to_owned)
                .or_else(|| Some(self.rename.as_ref()?.key.clone()));
            if let Some(key) = key {
                self.close_rename(kind, &key);
            }
            return Outcome::Done;
        }
        let text = match string_param(p, "text") {
            Ok(t) => t.map(str::to_owned),
            Err(e) => return e,
        };
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let legacy_pages = kind == NavKind::Pages && self.generic(NavKind::Pages).is_none();
        // The row: the one named, which a text was typed for, else the open editor's, else the cursor row; its route,
        // targets and current label.
        let named = or_return!(string_param(p, "row")).map(str::to_owned);
        let gone = named
            .as_ref()
            .is_some_and(|key| !legacy_pages && self.generic(kind).is_some_and(|n| n.node_of(key).is_none()));
        if gone {
            return failed(key!("props-gone"), &[]);
        }
        // Without a text the cursor row opens, also while another row's refused name stands in its field.
        let open = self.rename.as_ref().filter(|r| r.kind == kind && text.is_some());
        let key = match open {
            _ if named.is_some() => named,
            Some(r) => Some(r.key.clone()),
            None if legacy_pages => self.navigator_row_key(),
            None => self
                .generic(kind)
                .and_then(crate::navigators::Navigator::cursor_key),
        };
        let node = key.as_ref().and_then(|key| {
            self.generic(kind)
                .and_then(|n| n.node_of(key).map(|(_, node)| node.clone()))
        });
        let Some(route) = rename_route(kind, node.as_ref()) else {
            return Outcome::refused(if key.is_some() {
                key!("reason-nav-not-renamable")
            } else {
                key!("reason-no-nav-row")
            });
        };
        let Some(key) = key else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        // A device's tag goes through the Properties Tag field's own path.
        let (mut route_kind, mut path) = match route {
            RenameRoute::Field(k, p) => (k, p),
            RenameRoute::Tag(device) => return self.rename_tag(kind, key, device, text),
        };
        // A generated page of the Pages list renames its report block: the stored title, its `{n}` kept.
        let block = (kind == NavKind::Pages)
            .then(|| {
                let rows = self.page_rows();
                let row = match &node {
                    Some(n) if !legacy_pages => rows
                        .iter()
                        .find(|r| Some(r.id) == n.open.as_ref().map(|o| o.page)),
                    _ => crate::navigator::PageNavigator::page_of(&key, rows).map(|i| &rows[i]),
                };
                row.and_then(|r| r.block)
            })
            .flatten();
        let undefined = node
            .as_ref()
            .filter(|n| kind == NavKind::Potentials && n.define_at.is_some())
            .and_then(|n| n.records.first().copied());
        let (targets, label) = if let Some(block) = block {
            (route_kind, path) = ("report_block", "title");
            let stored = self
                .field_text(&[block], "report_block/title")
                .unwrap_or_default();
            (vec![block], stored)
        } else if legacy_pages {
            let rows = self.page_rows();
            match crate::navigator::PageNavigator::page_of(&key, rows) {
                Some(i) if !rows[i].generated => (vec![rows[i].id], rows[i].title.clone()),
                _ => {
                    return Outcome::refused(key!("reason-nav-not-renamable"));
                }
            }
        } else {
            let Some(node) = node else {
                return Outcome::refused(key!("reason-no-nav-row"));
            };
            let targets = row_targets(&node, route_kind, path);
            let label = match (kind, route_kind) {
                // The Pages table's title column.
                (NavKind::Pages, _) => {
                    let t = self.generic(kind).and_then(|n| n.table().map(Arc::clone));
                    t.and_then(|t| {
                        let c = t.columns.iter().position(|c| c.key == "title")?;
                        node.cells.get(c).cloned()
                    })
                    .unwrap_or_default()
                }
                // The stored title so placeholders such as {n} survive renaming (the row's label strips them).
                (_, "report_block") => self
                    .field_text(&targets, "report_block/title")
                    .unwrap_or_else(|| node.label.clone()),
                // The code as the Properties grid shows it (the row's label is the designation).
                (_, "structure_node") => self
                    .field_text(&targets, "structure_node/code")
                    .unwrap_or_else(|| node.label.clone()),
                _ => node.label.clone(),
            };
            (targets, label)
        };
        // A potential no definition names is named here too: its row is its lowest connection point.
        let targets = if targets.is_empty() && undefined.is_some() {
            undefined.into_iter().collect()
        } else {
            targets
        };
        if targets.is_empty() {
            return Outcome::refused(key!("reason-nav-not-renamable"));
        }
        let Some(text) = text else {
            self.rename = Some(NavRename {
                kind,
                key,
                text: label,
                tag: false,
            });
            return Outcome::Done;
        };
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let session = &project.session;
        let typed = session.typed_for(route_kind, path, &targets, &text);
        let value = match typed.and_then(|text| session.parse_field_input(route_kind, path, &text)) {
            Ok(parsed) => parsed.value,
            Err(InputError::Invalid(why)) => {
                return Outcome::Failed {
                    message: super::tools::rejected_words(&why),
                };
            }
            Err(InputError::UnknownPart(typed)) => return failed(key!("error-no-part"), &[&typed]),
            Err(InputError::NotOneOf { typed, options }) => {
                return Outcome::Failed {
                    message: crate::properties::not_one_of_text(route_kind, path, &typed, &options),
                };
            }
            Err(why @ InputError::Ambiguous { .. }) => {
                return Outcome::Failed {
                    message: super::tools::rejected_words(&why.why(&text)),
                };
            }
        };
        // A potential's row stands for the potential, defined or not: the name goes to every definition it has.
        if route_kind == "potential_def" {
            let outcome = self.commit_potential(targets[0], &[("name".to_owned(), value)]);
            if outcome == Outcome::Done {
                self.close_rename(kind, &key);
            }
            return outcome;
        }
        // A title in several languages keeps the others: the typed text writes the one the field opened on.
        let cmd = project.session.typed_edit(route_kind, path, &targets, &value);
        let outcome = self.commit_from_host(&cmd);
        if matches!(outcome, Outcome::Done) {
            self.close_rename(kind, &key);
        }
        outcome
    }
}

impl Frame {
    /// Closes the label editor of row `key` of navigator `kind`, where it is the one open; what Properties said of a tag
    /// typed there goes with it.
    fn close_rename(&mut self, kind: NavKind, key: &str) {
        let open = self.rename.take_if(|r| r.kind == kind && r.key == key);
        if open.is_some_and(|r| r.tag) {
            self.property_grid.error = None;
            self.property_grid.tag_proposal = None;
        }
    }

    /// The editable text of the sheet row `row` of `records` (one `Session::property_sheet` call); for a
    /// multi-language `MlText` object, the text of the language the field opens on and writes
    /// (`ew_api::output::table_edit::opened_language`), without `[+n]`.
    fn field_text(&self, records: &[Uuid], row: &str) -> Option<String> {
        let sheet = self.project.as_ref()?.session.property_sheet(records);
        let (_, prop_row) = crate::properties::find_row(&sheet, row)?;
        match &prop_row.value {
            ew_api::output::RowValue::One {
                json: Value::Object(map),
                ..
            } if matches!(prop_row.ty.inner(), crate::properties::FieldType::MlText) => {
                let lang = ew_api::output::table_edit::opened_language(
                    map,
                    sheet.languages.first().map(String::as_str),
                );
                map.get(&lang).and_then(Value::as_str).map(str::to_owned)
            }
            ew_api::output::RowValue::One { text, .. } => Some(text.clone()),
            _ => None,
        }
    }
}

impl Whole {
    /// F2 on a device row. Without `text` it opens the inline field on the whole tag (`-K12`, the
    /// Properties grid showing the device); with `text` the typed tag goes through the Properties Tag field's own
    /// path (`Whole::tag_rename_commit`): committed, the field closes; refused, it stays open with the grid's refusal
    /// and proposal under it (`Whole::nav_rename_error`).
    fn rename_tag(&mut self, kind: NavKind, key: String, device: Uuid, text: Option<String>) -> Outcome {
        let Some(text) = text else {
            let Some(label) = self.tag_rename_sheet(device) else {
                return Outcome::refused(key!("reason-nav-not-renamable"));
            };
            self.rename = Some(NavRename {
                kind,
                key,
                text: label,
                tag: true,
            });
            return Outcome::Done;
        };
        let outcome = self.tag_rename_commit(device, &text);
        if outcome == Outcome::Done {
            self.close_rename(kind, &key);
        }
        outcome
    }
}
