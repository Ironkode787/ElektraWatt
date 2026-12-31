// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One section of the property sheet: the catalogue's rows in order with their values over the
//! targets, the members the schema does not list, and the derived rows merged over several targets.
//!
//! Not here: the derived rows of each kind (`device_rows.rs`, `connection_rows.rs`, `page_rows.rs`,
//! `fluid_rows.rs`, `bus_rows.rs`); the sheet that orders the sections (`properties.rs`).

use std::collections::{BTreeMap, BTreeSet};

use ew_commands::Command as _;
use ew_commands::commands::{DUTY, takes_duty};
use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::Kind;
use serde_json::Value;

use super::bus_rows::{bus_address_in_words, plc_addresses_in_words, plc_slot_in_words};
use super::connection_rows::{ip_ends, potential_row, route_in_cells};
use super::context::SheetCx;
use super::fluid_rows::{fluid_line_rows, tube_length_estimate};
use super::{
    DerivedRow, PropRow, Provenance, RowAction, RowLabel, RowValue, SheetSection, added_numbers_read_only,
    json_at, lookup, ml_text, module_use_in_words, part_function_row, part_uses_in_words, profile_chooser,
    strip_accessories_in_words, terminal_levels_in_words, terminal_rows,
};
use crate::Session;
use crate::commands::SetFields;
use crate::commands::{MarkSupplyIn, SetProjectSettings, SetWorkshopStock};
use crate::output::fields::{
    Category, EditRoute, FIXED_SETTINGS, FieldReadOnly, FieldSpec, FieldType, absent_place,
    another_kind_of_thing, field_catalogue, format_with, made_by_a_member, route_of, segment,
};

/// A generated page's block by its title, in words; a block without one says so.
pub(super) fn block_words(title: &str) -> crate::Text {
    if title.trim().is_empty() {
        text!("block-untitled")
    } else {
        crate::Text::bare(title)
    }
}

/// The members of a list's item that hold the name a person gave it, in the order they are tried.
const NAME_MEMBERS: [&str; 4] = ["name", "label", "title", "heading"];

/// The name a person gave the list item `item`, which heads its row ([`RowLabel::stored`]): its first name member
/// ([`NAME_MEMBERS`]) that holds words, a text or a text in several languages; `None` for an item without one.
fn item_name(item: &Value) -> Option<crate::TextArg> {
    NAME_MEMBERS.iter().find_map(|member| match item.get(member)? {
        Value::String(s) if !s.trim().is_empty() => Some(crate::TextArg::Plain(s.clone())),
        object @ Value::Object(_) => serde_json::from_value::<ew_mltext::MlText>(object.clone())
            .ok()
            .filter(|ml| ml.neutral_or_first().is_some_and(|t| !t.trim().is_empty()))
            .map(crate::TextArg::Ml),
        _ => None,
    })
}

impl RowLabel {
    /// The label of a field of the catalogue: made here, where the walker makes the catalogue's rows, and nowhere else.
    fn field() -> RowLabel {
        RowLabel(super::Form::Field)
    }
}

/// The words of a member of a record's free members that the program itself writes or reads by name and that is no field
/// of the schema: what an importer keeps of its source (`qet.*`, `eplan.*`), each by the source it comes from, so that
/// "QET label" is no word beside the program's own label rows. A member the program names that is missing here has no
/// words (the walk over an import's sheets names it): `None` is for data that nobody in the program names.
pub(super) fn program_member_words(kind: &str, name: &str) -> Option<crate::Text> {
    Some(match name {
        // The parameters of a block's report kind, which the kind reads from the block's free members.
        "params" if kind == "report_block" => text!("field-word-params"),
        "qet.label" => text!("member-qet-label"),
        "qet.structure" => text!("member-qet-structure"),
        "qet.info" => text!("member-qet-info"),
        "qet.folio" => text!("member-qet-folio"),
        "qet.properties" => text!("member-qet-properties"),
        "qet.project_properties" => text!("member-qet-project-properties"),
        "qet.designation" => text!("member-qet-designation"),
        "qet.num" => text!("member-qet-num"),
        "qet.titleblock" => text!("member-qet-titleblock"),
        "qet.function" => text!("member-qet-function"),
        "qet.tension_protocol" => text!("member-qet-tension-protocol"),
        "qet.color" => text!("member-qet-color"),
        "qet.section" => text!("member-qet-section"),
        "eplan.part" => text!("member-eplan-part"),
        "eplan.structure" => text!("member-eplan-structure"),
        _ => return None,
    })
}

/// One row before the category order: whether it is derived.
pub(super) struct Built {
    pub(super) row: PropRow,
    pub(super) derived: bool,
}

/// Whether the row just pushed is the one at `rpath` and a person can edit it.
fn editable_parent(out: &[Built], rpath: &str) -> bool {
    out.last()
        .is_some_and(|b| b.row.path == rpath && matches!(b.row.route, EditRoute::FieldsSet { .. }))
}

/// A tagged value whose row is typed in the words it shows (a scale's `1:5`, a cable's length, a wire number, a bus address)
/// has no member rows: they are a second way to the one value.
fn drop_members_of_typed_rows(cx: &SheetCx<'_>, kind: &str, built: &mut Vec<Built>) {
    let typed: Vec<String> = built
        .iter()
        .filter(|b| !b.derived && matches!(b.row.ty.inner(), FieldType::Variant(_)))
        .filter(|b| match &b.row.value {
            RowValue::One { json, text } => cx.reads_back(kind, &b.row.path, text, json),
            _ => false,
        })
        .map(|b| format!("{}.", b.row.path))
        .collect();
    built.retain(|b| b.derived || !typed.iter().any(|p| b.row.path.starts_with(p)));
}

/// The values of a row over the targets: `None` where absent or `null`.
fn values_at<'v>(jsons: &'v [Value], path: &str) -> Vec<Option<&'v Value>> {
    jsons
        .iter()
        .map(|j| json_at(j, path).filter(|v| !v.is_null()))
        .collect()
}

/// The row value of `values`.
pub(super) fn row_value(cx: &SheetCx<'_>, ty: &FieldType, values: &[Option<&Value>]) -> RowValue {
    if values.iter().all(Option::is_none) {
        return RowValue::Absent;
    }
    let distinct: BTreeMap<String, Option<&Value>> = values
        .iter()
        .map(|v| (v.map_or_else(|| "null".to_owned(), |x| x.to_string()), *v))
        .collect();
    if distinct.len() == 1 {
        let json = values[0].cloned().unwrap_or(Value::Null);
        let text = format_with(cx, ty, &json);
        return RowValue::One { json, text };
    }
    // The texts in the order a person reads them (natural order of the text, then its bytes, then the JSON), so a
    // link's value lists records by label, never by the UUIDs it holds.
    let mut texts: Vec<(String, &String)> = distinct
        .iter()
        .map(|(json, v)| (v.map_or_else(String::new, |x| format_with(cx, ty, x)), json))
        .collect();
    texts.sort_by(|(a, ja), (b, jb)| {
        ew_mltext::natural_cmp(a, b)
            .then_with(|| a.cmp(b))
            .then_with(|| ja.cmp(jb))
    });
    RowValue::Varies {
        count: distinct.len(),
        texts: texts.into_iter().take(8).map(|(t, _)| t).collect(),
    }
}

/// The context of a section's rows.
struct SectionCx<'a, 'q> {
    cx: &'a SheetCx<'q>,
    kind: &'static str,
    catalogue: &'a [FieldSpec],
    jsons: &'a [Value],
    generated: Option<&'a str>,
    /// The narrowing of a released or withdrawn revision.
    closed: Option<crate::Text>,
}

impl SectionCx<'_, '_> {
    /// The row of the node at `gpath` (catalogue) / `rpath` (with indices), then its subtree.
    fn emit(&self, spec: &FieldSpec, rpath: &str, depth: u8, out: &mut Vec<Built>) {
        let mut values = values_at(self.jsons, rpath);
        // An optional group a member makes, with nothing set (`"address": {}`, as an earlier Clear stored it), is not there.
        if spec.ty.is_optional() && made_by_a_member(self.kind, &spec.path, &spec.ty) {
            for v in &mut values {
                *v = v.filter(|v| !v.as_object().is_some_and(serde_json::Map::is_empty));
            }
        }
        let value = row_value(self.cx, &spec.ty, &values);
        // Flatten bare container headers on Project (`master`, `settings`, `settings.workshop`), emitting their
        // children directly at depth 0 in their split categories.
        if (depth == 0 && self.kind == "project" && ["master", "settings"].contains(&rpath))
            || (self.kind == "project" && rpath == "settings.workshop")
        {
            if let FieldType::Group(children) = spec.ty.inner() {
                for c in children {
                    let seg = segment(&c.name);
                    let gchild = format!("{}.{seg}", spec.path);
                    if let Some(cs) = self.catalogue.iter().find(|s| s.path == gchild) {
                        self.emit(cs, &format!("{rpath}.{seg}"), depth, out);
                    }
                }
                let listed: Vec<&str> = children.iter().map(|c| c.name.as_str()).collect();
                self.emit_unlisted(rpath, &listed, spec.category, depth, out);
            }
            return;
        }
        // A device's PLC aspect is no value a person types:
        // a station comes with its CPU's part and a card's station is chosen by attaching the card, so the aspect has
        // no row of its own, absent or present, and a present one shows its members (the role and the order in words).
        if depth == 0 && self.kind == "device" && ["plc_station", "plc_module"].contains(&rpath) {
            if value == RowValue::Absent || values.iter().any(Option::is_none) {
                return;
            }
            if let FieldType::Group(children) = spec.ty.inner() {
                for c in children {
                    let seg = segment(&c.name);
                    let gchild = format!("{}.{seg}", spec.path);
                    if let Some(cs) = self.catalogue.iter().find(|s| s.path == gchild) {
                        self.emit(cs, &format!("{rpath}.{seg}"), depth, out);
                    }
                }
            }
            return;
        }
        // A duty is an actuator's, its set pressure a regulator's (doc 11 §5.7 rule 1): another device has no row of a
        // member it does not take, a value it holds kept unread. Devices that have no member in common (a regulator and
        // a cylinder) have no Duty.
        if self.kind == "device" && (rpath == "duty" || rpath.starts_with("duty.")) {
            let all_take = |m: &str| {
                self.jsons.iter().all(|j| {
                    (j.get("id").and_then(Value::as_str))
                        .and_then(|s| s.parse::<Uuid>().ok())
                        .is_some_and(|d| takes_duty(self.cx.q, Id::from_uuid(d), m))
                })
            };
            let shown = match rpath.strip_prefix("duty.") {
                Some(member) => all_take(member),
                None => DUTY.iter().any(|(m, _)| all_take(m)),
            };
            if !shown {
                return;
            }
        }
        // What the thing is not has no row: a device's place in a parent it does not have, a legend list's first folio
        // and section (its pages follow its layout page, which its row names, doc 12 §5.4), and what belongs to another
        // kind of thing (an empty aspect of a device, a graphic's other shapes).
        let not_this = value == RowValue::Absent
            && match (self.kind, rpath) {
                ("device", "position") => values_at(self.jsons, "parent").iter().all(Option::is_none),
                ("report_block", "first_folio" | "section") => {
                    values_at(self.jsons, "layout_page").iter().all(Option::is_some)
                }
                _ => another_kind_of_thing(self.kind, rpath),
            };
        if not_this {
            return;
        }
        let mut route = spec.route.clone();
        if let Some(why) = &self.closed {
            route = EditRoute::ReadOnly(FieldReadOnly::Narrowed { why: why.clone() });
        }
        // A group that is not there and that no one member makes (a bus line's plug, a module's safety data) keeps its
        // heading, read-only, naming the place that makes it; its members have no rows.
        let unmade = value == RowValue::Absent
            && spec.ty.is_optional()
            && matches!(spec.ty.inner(), FieldType::Group(_))
            && !made_by_a_member(self.kind, &spec.path, &spec.ty);
        if unmade
            && route.is_editable()
            && let Some(place) = absent_place(self.kind, &spec.path)
        {
            let command = match &route {
                EditRoute::FieldsSet { .. } => SetFields::NAME.to_owned(),
                EditRoute::Command { command } => command.clone(),
                _ => SetProjectSettings::NAME.to_owned(),
            };
            route = EditRoute::ReadOnly(FieldReadOnly::Command {
                command,
                action: Some(place),
            });
        }
        let provenance = match (&value, self.generated) {
            (_, Some(block)) => Provenance::Generated {
                block: block_words(block),
            },
            (RowValue::Varies { count, .. }, _) => Provenance::Varies { count: *count },
            (RowValue::One { json, .. }, _) if matches!(spec.ty.inner(), FieldType::Link { kind } if kind == "part") => {
                library_provenance(self.cx.q, json).unwrap_or(Provenance::Authored)
            }
            _ => Provenance::Authored,
        };
        let mut actions = Vec::new();
        if route.is_editable() && self.generated.is_none() {
            if crate::output::fields::edit_offered(self.kind, &spec.path, &spec.ty, &route) {
                actions.push(RowAction::Edit);
            }
            // A group that is not there has nothing to clear. A flag that is set (a wire's Shielded) is cleared back to not
            // set, its member taken away: no record kind requires a flag.
            let absent_group = value == RowValue::Absent && matches!(spec.ty.inner(), FieldType::Group(_));
            let set_flag = spec.ty == FieldType::Bool && value != RowValue::Absent;
            if (spec.ty.is_optional() || matches!(spec.ty.inner(), FieldType::List(_)) || set_flag)
                && !absent_group
            {
                actions.push(RowAction::Clear);
            }
        }
        out.push(Built {
            row: PropRow {
                key: format!("{}/{rpath}", self.kind),
                path: rpath.to_owned(),
                category: spec.category,
                depth,
                ty: spec.ty.clone(),
                value: value.clone(),
                provenance,
                actions,
                route,
                identifier: spec.identifier,
                source: None,
                named_reference: false,
                label: RowLabel::field(),
                link: None,
                note: None,
                words: Vec::new(),
            },
            derived: false,
        });
        let device_aspect =
            depth == 0 && self.kind == "device" && ew_commands::commands::ASPECTS.contains(&rpath);
        match spec.ty.inner() {
            FieldType::Group(children) => {
                // An optional group that is not there (a party's address, a project's supply) is a heading over its parts,
                // each empty and typed in words: setting the first makes the group. A device's absent aspect has no rows,
                // and a basic or macro project has no supply to set (FR-PRJ-026), so it shows no rows that could only refuse.
                let no_supply = self.kind == "project"
                    && (rpath == "supply" || rpath.starts_with("supply."))
                    && self.cx.q.project().kind != ew_schema::ProjectKind::Schematic;
                if value == RowValue::Absent && (device_aspect || no_supply) {
                    return;
                }
                // A group that one member cannot make stands as its heading alone, read-only (above).
                if unmade {
                    return;
                }
                if device_aspect && values.iter().any(Option::is_none) {
                    return;
                }
                for c in children {
                    let seg = segment(&c.name);
                    let gchild = format!("{}.{seg}", spec.path);
                    if let Some(cs) = self.catalogue.iter().find(|s| s.path == gchild) {
                        self.emit(cs, &format!("{rpath}.{seg}"), depth.saturating_add(1), out);
                    }
                }
                let listed: Vec<&str> = children.iter().map(|c| c.name.as_str()).collect();
                self.emit_unlisted(rpath, &listed, spec.category, depth.saturating_add(1), out);
            }
            FieldType::List(_) => {
                let RowValue::One {
                    json: Value::Array(items),
                    ..
                } = &value
                else {
                    return;
                };
                let gchild = format!("{}[]", spec.path);
                if let Some(cs) = self.catalogue.iter().find(|s| s.path == gchild) {
                    let names: Vec<Option<crate::TextArg>> = items.iter().map(item_name).collect();
                    for (i, name) in names.iter().enumerate() {
                        let first = out.len();
                        self.emit(cs, &format!("{rpath}[{i}]"), depth.saturating_add(1), out);
                        // The heading of one item is the name a person gave it, else the list's singular with its number
                        // (the shell's: "Party 5"); a name another item holds too is followed by that ("Sample Designer
                        // (Party 5)"), so that no two items of one list read alike.
                        if let (Some(name), Some(heading)) = (name, out.get_mut(first)) {
                            let words = name.english();
                            let shared = names.iter().enumerate().any(|(j, other)| {
                                j != i && other.as_ref().is_some_and(|o| o.english() == words)
                            });
                            heading.row.label = if shared {
                                RowLabel(super::Form::Shared(crate::Text::bare(name.clone())))
                            } else {
                                RowLabel::stored(name.clone())
                            };
                        }
                    }
                }
            }
            // The members of the form a tagged value holds are rows of their own, each with its type's editor; the form
            // is the row's own choice. A member that is a reference or has no words (a cable, a JSON value) is no row of its
            // own. A set of one member writes the one stored value whole.
            FieldType::Variant(_) if self.generated.is_none() && editable_parent(out, rpath) => {
                let RowValue::One {
                    json: Value::Object(held),
                    ..
                } = &value
                else {
                    return;
                };
                let Some(tag) = held.keys().next().filter(|_| held.len() == 1) else {
                    return;
                };
                let member = segment(tag);
                let node = format!("{}.{member}", spec.path);
                if let Some(cs) = self.catalogue.iter().find(|s| s.path == node) {
                    let from = out.len();
                    self.emit(cs, &format!("{rpath}.{member}"), depth.saturating_add(1), out);
                    let mut rows: Vec<Built> = (out.split_off(from).into_iter())
                        .filter(|b| {
                            !matches!(
                                b.row.ty.inner(),
                                FieldType::Uuid | FieldType::Json | FieldType::Any | FieldType::Endpoint
                            )
                        })
                        .collect();
                    // A member that is a group of parts with rows of their own is a heading over them, as a map is;
                    // one that can be taken off (a bus line's plug) keeps its row, whose Clear takes it off.
                    for i in 0..rows.len() {
                        let within = format!("{}.", rows[i].row.path);
                        let parts = rows[i + 1..]
                            .iter()
                            .any(|b| b.row.path.starts_with(&within) && b.row.route.is_editable());
                        if parts && matches!(rows[i].row.ty.inner(), FieldType::Group(_)) {
                            if rows[i].row.actions.contains(&RowAction::Clear) {
                                // It is cleared or its parts edited: no editor opens on a group.
                                rows[i].row.actions.retain(|a| *a != RowAction::Edit);
                            } else {
                                rows[i].row.route = EditRoute::ReadOnly(FieldReadOnly::NoCommand);
                                rows[i].row.actions.clear();
                            }
                        }
                    }
                    out.extend(rows);
                }
            }
            // The cells of a map under free keys are rows of their own; the map itself is a heading.
            FieldType::Map(inner) if self.generated.is_none() && editable_parent(out, rpath) => {
                let RowValue::One {
                    json: Value::Object(cells),
                    ..
                } = &value
                else {
                    return;
                };
                if let Some(parent) = out.last_mut().filter(|b| b.row.path == rpath) {
                    parent.row.route = EditRoute::ReadOnly(FieldReadOnly::NoCommand);
                    parent.row.actions.clear();
                }
                for key in cells.keys() {
                    let member = FieldSpec {
                        kind: self.kind.to_owned(),
                        path: format!("{}.{}", spec.path, segment(key)),
                        ty: (**inner).clone(),
                        category: spec.category,
                        route: spec.route.clone(),
                        identifier: false,
                    };
                    self.emit(
                        &member,
                        &format!("{rpath}.{}", segment(key)),
                        depth.saturating_add(1),
                        out,
                    );
                }
            }
            _ => {}
        }
    }

    /// The members of the object at `rpath` that the schema does not list, as `Any` rows, in byte order of
    /// their names; for the project's `settings` the fixed rows too.
    fn emit_unlisted(
        &self,
        rpath: &str,
        listed: &[&str],
        category: Category,
        depth: u8,
        out: &mut Vec<Built>,
    ) {
        let mut names: BTreeSet<String> = BTreeSet::new();
        for j in self.jsons {
            let obj = if rpath.is_empty() {
                Some(j)
            } else {
                json_at(j, rpath)
            };
            if let Some(Value::Object(m)) = obj {
                names.extend(
                    m.keys()
                        .filter(|k| !listed.contains(&k.as_str()) && !k.starts_with('$'))
                        .cloned(),
                );
            }
        }
        if self.kind == "project" && rpath == "settings" {
            names.extend(FIXED_SETTINGS.iter().map(|s| (*s).to_owned()));
        }
        for name in names {
            // The company's members are rows of their own (the company name, the notice, the logo): no row for the member.
            if rpath.is_empty() && self.kind == "project" && name == ew_schema::COMPANY_MEMBER {
                continue;
            }
            let path = if rpath.is_empty() {
                segment(&name)
            } else {
                format!("{rpath}.{}", segment(&name))
            };
            let fixed = self.catalogue.iter().find(|s| s.path == path);
            let spec = match fixed {
                Some(s) => s.clone(),
                None => {
                    let exposure = |n: &str| {
                        ew_commands::CommandRegistry::builtin()
                            .get(n)
                            .map(|e| e.meta().exposure)
                    };
                    FieldSpec {
                        kind: self.kind.to_owned(),
                        path: path.clone(),
                        ty: FieldType::Any,
                        category: if rpath.is_empty() {
                            Category::Extra
                        } else {
                            category
                        },
                        route: route_of(self.kind, &path, &exposure),
                        identifier: false,
                    }
                }
            };
            let first = out.len();
            self.emit(&spec, &path, depth, out);
            // A member the schema does not list is the catalogue's (the program's settings), one an importer keeps (worded by
            // its source), or free data that nobody in the program names (a newer format's, a plugin's): only that one is
            // shown by the name it was stored by.
            if fixed.is_none() {
                let label = match program_member_words(self.kind, &name) {
                    Some(words) => RowLabel::from(words),
                    None => RowLabel::stored(name.clone()),
                };
                for b in &mut out[first..] {
                    b.row.label = label.clone();
                }
            }
        }
    }
}

/// The project's sets edited in a place of their own stand as one read-only row each with a link there, its refusal
/// naming that place (doc 16 §6.1): the workshop stock as its number of parts with Open in Parts (Parts ▸ Workshop
/// stock edits it), its parts no rows; the text styles with Text styles… (whose dialog holds the typeface too, which is
/// no row).
fn sets_edited_elsewhere(built: &mut Vec<Built>) {
    const STOCK: &str = "settings.workshop.stock";
    built.retain(|b| {
        !(b.row
            .path
            .strip_prefix(STOCK)
            .is_some_and(|tail| tail.starts_with('['))
            || b.row.path == "settings.typeface"
            || b.row.path.starts_with("settings.typeface."))
    });
    for b in built.iter_mut() {
        if b.row.path == STOCK {
            let parts = match &b.row.value {
                RowValue::One { json, .. } => json.as_array().map_or(0, Vec::len),
                _ => 0,
            };
            b.row.words = vec![crate::package::counted("props-stock-parts", parts)];
            b.row.link = Some(super::RowLink {
                label: text!("action-edit-stock-link"),
                actions: vec![("parts.stock", Value::Null)],
            });
            // Read-only, Parts ▸ Workshop stock in its reason.
            b.row.route = EditRoute::ReadOnly(FieldReadOnly::Command {
                command: SetWorkshopStock::NAME.to_owned(),
                action: Some(text!("where-edited-stock")),
            });
            b.row
                .actions
                .retain(|a| !matches!(a, RowAction::Edit | RowAction::Clear));
        } else if b.row.path == "settings.text_styles" {
            // Read-only with Text styles… for its place, as the catalogue routes it.
            b.row.words = Vec::new();
            b.row.link = Some(super::RowLink {
                label: text!("action-text-styles-link"),
                actions: vec![("text_styles.open", Value::Null)],
            });
        } else if b.row.path == "settings.revision_label" {
            // The open revision's label is edited in Title block fields… (Page); the label format itself is not
            // settable yet (`SETTABLE_SETTINGS` leaves it out).
            b.row.link = Some(super::RowLink {
                label: text!("action-title-block-link"),
                actions: vec![("page.title_block", Value::Null)],
            });
            b.row.route = EditRoute::ReadOnly(FieldReadOnly::Command {
                command: "page.title_block".to_owned(),
                action: Some(text!("where-edited-revision-label")),
            });
            b.row
                .actions
                .retain(|a| !matches!(a, RowAction::Edit | RowAction::Clear));
        }
    }
}

/// A junction's Wiring and Sequence rows open the dialog that edits them, Junction sequence… (doc 08 §3.2).
fn junction_links(built: &mut [Built]) {
    for b in built.iter_mut() {
        if matches!(b.row.path.as_str(), "wiring" | "sequence") {
            b.row.link = Some(super::RowLink {
                label: text!("action-junction-link"),
                actions: vec![("junction.open", Value::Null)],
            });
        }
    }
}

/// The rows of the workshop settings that are not set (doc 13 §2.3: Ferrules, Two wires in one clamp, Marker text, Mark
/// cable cores, Mark jumpers; doc 12 §12.5: Reserve per end, Duct fill limit, Door loop; doc 07 §2.5: Cut to): the value
/// that applies, its default, with the chip "project default".
fn workshop_defaults(cx: &SheetCx<'_>, built: &mut [Built]) {
    let (rail, duct) = (
        ew_derive::layout::rail_fixing_default(),
        ew_derive::layout::duct_fixing_default(),
    );
    let defaults = [
        (
            "project/settings.workshop.ferrules",
            serde_json::to_value(ew_schema::FerruleRule::default()),
        ),
        (
            "project/settings.workshop.two_wires",
            serde_json::to_value(ew_schema::TwoWires::default()),
        ),
        (
            "project/settings.workshop.marking",
            serde_json::to_value(ew_schema::Marking::default()),
        ),
        ("project/settings.workshop.mark_cores", Ok(Value::Bool(false))),
        ("project/settings.workshop.mark_jumpers", Ok(Value::Bool(false))),
        (
            "project/settings.workshop.device_labels",
            serde_json::to_value(ew_schema::DeviceLabels::default()),
        ),
        // The holes (doc 12 §10.3, doc 12 §2.8): Fixing holes, Rail fixing, Duct fixing, Web between holes,
        // Measured from.
        (
            "project/settings.workshop.fixing",
            serde_json::to_value(ew_schema::FixingRule::default()),
        ),
        (
            "project/settings.workshop.rail_fixing.screw",
            serde_json::to_value(&rail.screw),
        ),
        (
            "project/settings.workshop.rail_fixing.pitch",
            Ok(Value::from(rail.pitch.0)),
        ),
        (
            "project/settings.workshop.rail_fixing.from_end",
            Ok(Value::from(rail.from_end.0)),
        ),
        (
            "project/settings.workshop.duct_fixing.screw",
            serde_json::to_value(&duct.screw),
        ),
        (
            "project/settings.workshop.duct_fixing.pitch",
            Ok(Value::from(duct.pitch.0)),
        ),
        (
            "project/settings.workshop.duct_fixing.from_end",
            Ok(Value::from(duct.from_end.0)),
        ),
        (
            "project/settings.workshop.min_web",
            Ok(Value::from(crate::checks::rules::holes::DEFAULT_WEB.0)),
        ),
        (
            "project/settings.workshop.datum",
            serde_json::to_value(ew_schema::Corner::default()),
        ),
        (
            "project/settings.workshop.reserve",
            Ok(Value::from(ew_derive::layout::RESERVE.0)),
        ),
        (
            "project/settings.workshop.fill_limit",
            Ok(Value::from(ew_derive::layout::FILL_LIMIT)),
        ),
        (
            "project/settings.workshop.door_loop",
            Ok(Value::from(ew_derive::layout::DOOR_LOOP.0)),
        ),
        (
            "project/settings.workshop.cut_increment",
            Ok(Value::from(ew_derive::CUT_INCREMENT.0)),
        ),
    ];
    for b in built.iter_mut().filter(|b| b.row.value == RowValue::Absent) {
        if let Some((_, Ok(json))) = defaults.iter().find(|(key, _)| *key == b.row.key) {
            let text = match json {
                Value::String(word) => word.clone(),
                // A length, as its row prints a value set.
                Value::Number(_) if *b.row.ty.inner() == FieldType::Nm => format_with(cx, &b.row.ty, json),
                other => other.to_string(),
            };
            b.row.value = RowValue::One {
                json: json.clone(),
                text,
            };
            b.row.provenance = Provenance::Derived {
                via: text!("via-project-default"),
            };
        }
    }
}

/// The row Label file of the workshop settings (doc 13-package §7.3): the label file's export profile in a line ("Excel ·
/// Text 1, Text 2, Text 3, Copies, For") with Change…, which opens its form, in place of the stored profile's rows.
fn label_file_row(q: &Q, built: &mut Vec<Built>) {
    const PATH: &str = "settings.workshop.label_profile";
    // It stands among the workshop's rows, as one of them, in the order of their paths.
    let Some((category, depth)) = built
        .iter()
        .find(|b| b.row.path == "settings.workshop.ferrules")
        .map(|b| (b.row.category, b.row.depth))
    else {
        return;
    };
    built.retain(|b| !b.row.path.starts_with(PATH));
    let workshop = |b: &Built| b.row.path.starts_with("settings.workshop.") && b.row.depth == depth;
    let at = built
        .iter()
        .position(|b| workshop(b) && b.row.path.as_str() > PATH)
        .or_else(|| built.iter().rposition(workshop).map(|i| i + 1));
    let held = q.project().settings.workshop.label_profile.is_some();
    // Worded where the row is drawn (`words`); its English is the value the command line prints.
    let summary = crate::labels::LabelProfile::of(q).summary();
    let text = summary.english();
    let mut row = derived(DerivedRow {
        kind: "project",
        name: "label_file",
        label: text!("field-project-settings-workshop-label-profile").into(),
        partner: Some((PATH, Session::editable(Kind::Project, PATH), false)),
        category,
        ty: FieldType::Text,
        value: RowValue::One {
            json: Value::String(text.clone()),
            text,
        },
        provenance: if held {
            Provenance::Authored
        } else {
            Provenance::Derived {
                via: text!("via-project-default"),
            }
        },
        actions: Vec::new(),
    });
    row.row.key = format!("project/{PATH}");
    row.row.depth = depth;
    row.row.words = vec![summary];
    // A row of the stored settings, in their order, not a derived row first in its category.
    row.derived = false;
    row.row.link = Some(super::RowLink {
        label: text!("label-file-change"),
        actions: vec![("labels.columns", Value::Object(serde_json::Map::new()))],
    });
    built.insert(at.unwrap_or(built.len()), row);
}

/// Editable title-block Notice row (`project/[ew.company].notice`) backed by `project.company.set`.
fn company_notice_row(q: &Q, cx: &SheetCx<'_>, built: &mut Vec<Built>) {
    const PATH: &str = "[ew.company].notice";
    built.retain(|b| b.row.path != PATH);
    let notice = q
        .project()
        .extra
        .get(ew_schema::COMPANY_MEMBER)
        .and_then(|c| c.get("notice"))
        .filter(|v| !v.is_null() && !matches!(v, Value::Object(m) if m.is_empty()));
    let value = match notice {
        Some(n) => RowValue::One {
            json: n.clone(),
            text: format_with(cx, &FieldType::MlText, n),
        },
        None => RowValue::Absent,
    };
    let route = Session::editable(Kind::Project, PATH);
    let mut actions = Vec::new();
    if route.is_editable() {
        actions.push(RowAction::Edit);
        if value != RowValue::Absent {
            actions.push(RowAction::Clear);
        }
    }
    built.push(Built {
        row: PropRow {
            key: format!("project/{PATH}"),
            path: PATH.to_owned(),
            category: Category::Texts,
            depth: 0,
            ty: FieldType::MlText,
            value,
            provenance: Provenance::Authored,
            actions,
            route,
            identifier: false,
            source: None,
            named_reference: false,
            label: text!("field-word-notice").into(),
            link: None,
            note: None,
            words: Vec::new(),
        },
        derived: false,
    });
}

/// The Company logo row (`project/[ew.company].logo`), read-only: the format of the image the project holds, chosen in
/// the company standard's wizard, whose place its reason names (its field's route). A project without a logo shows no
/// row. It is the member's last part that was no row.
fn company_logo_row(q: &Q, built: &mut Vec<Built>) {
    const PATH: &str = "[ew.company].logo";
    let Some(logo) = ew_schema::company_logo(&q.project().extra, |_| None) else {
        return;
    };
    let text = logo.format.name().to_owned();
    let json = serde_json::to_value(logo).unwrap_or(Value::Null);
    built.push(Built {
        row: PropRow {
            key: format!("project/{PATH}"),
            path: PATH.to_owned(),
            category: Category::Texts,
            depth: 0,
            ty: FieldType::Text,
            value: RowValue::One { json, text },
            provenance: Provenance::Authored,
            actions: Vec::new(),
            route: Session::editable(Kind::Project, PATH),
            identifier: false,
            source: None,
            named_reference: false,
            label: text!("field-word-logo").into(),
            link: None,
            note: None,
            words: Vec::new(),
        },
        derived: false,
    });
}

/// Editable Company name row (`party.panel_builder.name`) backed by `project.company.set` ([`company_edit`]).
fn company_name_row(q: &Q, cx: &SheetCx<'_>, built: &mut Vec<Built>) {
    let party = q
        .project()
        .parties
        .iter()
        .find(|p| p.role == ew_schema::PartyRole::PanelBuilder);
    let name = party.map(|p| &p.name).filter(|n| !n.is_empty());
    let value = match name {
        Some(ml) => {
            let json = serde_json::to_value(ml).unwrap_or(Value::Null);
            let text = format_with(cx, &FieldType::MlText, &json);
            RowValue::One { json, text }
        }
        None => RowValue::Absent,
    };
    let route = Session::editable(Kind::Project, "party.panel_builder.name");
    let mut actions = Vec::new();
    if route.is_editable() {
        actions.push(RowAction::Edit);
        if value != RowValue::Absent {
            actions.push(RowAction::Clear);
        }
    }
    built.push(derived(DerivedRow {
        kind: "project",
        name: "company_name",
        label: text!("field-project-derived-company-name").into(),
        partner: Some(("party.panel_builder.name", route, false)),
        category: Category::Identity,
        ty: FieldType::MlText,
        value,
        provenance: Provenance::Authored,
        actions,
    }));
}

/// The text typed into a company row (`input`) over the text the row holds (`existing`): set in the project's source
/// language `source` (empty: that language removed), else the neutral text (empty: none); a text of several languages
/// given as its JSON object whole; `{}` none.
fn typed_mltext(
    existing: Option<&ew_mltext::MlText>,
    source: Option<&ew_mltext::LangTag>,
    input: &str,
) -> ew_mltext::MlText {
    if input.trim() == "{}" {
        return ew_mltext::MlText::default();
    }
    if input.trim_start().starts_with('{')
        && let Ok(ml) = serde_json::from_str::<ew_mltext::MlText>(input)
    {
        return ml;
    }
    let mut ml = existing.cloned().unwrap_or_default();
    match source {
        Some(lang) if input.is_empty() => {
            ml.remove_lang(lang);
        }
        Some(lang) => {
            ml.set_lang(lang.clone(), input);
        }
        None if input.is_empty() => ml = ew_mltext::MlText::default(),
        None => ml = ew_mltext::MlText::neutral(input),
    }
    ml
}

/// The edit of a company row (doc 16 §9.2): the notice (`[ew.company].notice`, [`company_notice_row`]) or the company
/// name (`party.panel_builder.name`, [`company_name_row`]) as `text`, both through `project.company.set`, the one
/// command of the company (an empty name keeps the party, an empty notice goes); `None` for another row.
pub(in crate::output) fn company_edit(q: &Q, row: &str, text: &str) -> Option<crate::commands::SetCompany> {
    let project = q.project();
    let source = project.languages.as_ref().map(|l| &l.source);
    let (member, existing) = match row {
        "[ew.company].notice" => (
            "notice",
            project
                .extra
                .get(ew_schema::COMPANY_MEMBER)
                .and_then(|c| c.get("notice"))
                .and_then(|v| serde_json::from_value(v.clone()).ok()),
        ),
        "party.panel_builder.name" => (
            "name",
            project
                .parties
                .iter()
                .find(|p| p.role == ew_schema::PartyRole::PanelBuilder)
                .map(|p| p.name.clone()),
        ),
        _ => return None,
    };
    let text = Some(typed_mltext(existing.as_ref(), source, text));
    let (name, notice) = if member == "name" {
        (text, None)
    } else {
        (None, text)
    };
    Some(crate::commands::SetCompany {
        name,
        notice,
        personal_data: None,
        logo: None,
    })
}

/// The library provenance of a part reference: the embedded copy by its part number, as the Libraries navigator names it,
/// and its version.
fn library_provenance(q: &Q, json: &Value) -> Option<Provenance> {
    let copy = Uuid::parse_str(json.get("copy")?.as_str()?).ok()?;
    let p = q.parts().get(Id::from_uuid(copy))?;
    Some(Provenance::Library {
        item: crate::Text::bare(format!("{} v{}", p.item.part_number, p.version)),
    })
}

/// A derived row of a property sheet.
pub(super) fn derived(d: DerivedRow<'_>) -> Built {
    Built {
        row: d.row(),
        derived: true,
    }
}

/// Whether junction `j` is a tee: fluid lines meet at it.
fn is_tee(q: &Q, j: Id<ew_schema::Junction>) -> bool {
    let lines = q.idx().connections_at(EndpointKey::Junction(j));
    (lines.into_iter()).any(|c| {
        (q.connections().get(c)).is_some_and(|c| matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)))
    })
}

/// The merged value and provenance of a derived row over several targets: one value and one provenance
/// when every target agrees, else `Varies`.
pub(super) fn merge(
    cx: &SheetCx<'_>,
    ty: &FieldType,
    per: Vec<(Option<Value>, Provenance)>,
) -> (RowValue, Provenance) {
    let values: Vec<Option<&Value>> = per.iter().map(|(v, _)| v.as_ref()).collect();
    let value = row_value(cx, ty, &values);
    let provenances: BTreeSet<String> = per.iter().map(|(_, p)| format!("{p:?}")).collect();
    match (&value, provenances.len()) {
        (RowValue::Varies { count, .. }, _) => (value.clone(), Provenance::Varies { count: *count }),
        (_, 1) => (
            value,
            per.into_iter().next().map_or(Provenance::Authored, |(_, p)| p),
        ),
        (_, n) => (value, Provenance::Varies { count: n }),
    }
}

/// The name a profile declares (`0.75/1.5`), else its key.
pub(super) fn profile_name(q: &Q, member: &str, key: &str, source: Option<&str>) -> String {
    q.project()
        .settings
        .extra
        .get(member)
        .filter(|p| p.get("key").and_then(Value::as_str) == Some(key))
        .and_then(|p| p.get("name"))
        .map(|n| ml_text(n, source))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| key.to_owned())
}

impl Session {
    /// One section's rows.
    pub(super) fn section(
        &self,
        q: &Q,
        cx: &SheetCx<'_>,
        kind: Kind,
        targets: Vec<Uuid>,
        generated: Option<&str>,
    ) -> SheetSection {
        let name = kind.name();
        let mut jsons: Vec<Value> = targets
            .iter()
            .filter_map(|id| lookup(q, *id).map(|(_, v)| v))
            .collect();
        // A fluid line's line kind is its row `line_kind` (`kind.fluid.line_kind`), shown when every
        // target is a fluid line.
        let fluid_lines = kind == Kind::Connection
            && !jsons.is_empty()
            && jsons
                .iter()
                .all(|j| j.get("kind").is_some_and(|k| k.get("fluid").is_some()));
        if fluid_lines {
            for j in &mut jsons {
                let word = j["kind"]["fluid"]
                    .get("line_kind")
                    .cloned()
                    .unwrap_or_else(|| Value::String("working".into()));
                j[crate::output::fields::LINE_KIND] = word;
                // The tube table's cells: the tube part set on the line's tube and the tube's typed length.
                let set = j["id"]
                    .as_str()
                    .and_then(|id| id.parse::<Uuid>().ok())
                    .map(|id| ew_derive::set_on_tube(q, ew_ids::Id::from_uuid(id)))
                    .unwrap_or_default();
                j[crate::output::fields::TUBE_PART] = serde_json::json!(set.tube.part);
                j[crate::output::fields::TUBE_LENGTH] = serde_json::json!(set.length);
            }
        }
        // A medium's default tube is the row `tube_part` (`default_tube.part`), as a line's tube part is.
        if kind == Kind::Medium {
            for j in &mut jsons {
                j[crate::output::fields::TUBE_PART] =
                    j.pointer("/default_tube/part").cloned().unwrap_or(Value::Null);
            }
        }
        let catalogue = field_catalogue(name).unwrap_or_else(|| Vec::new().into());
        let closed = if kind == Kind::Revision {
            jsons
                .iter()
                .find(|j| {
                    j.get("state")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s != "open")
                })
                .map(|j| {
                    let label = j.get("label").and_then(Value::as_str).unwrap_or("");
                    text!("narrowed-released", label.to_owned())
                })
        } else {
            None
        };
        let scx = SectionCx {
            cx,
            kind: name,
            catalogue: &catalogue,
            jsons: &jsons,
            generated: if kind == Kind::ReportBlock {
                generated
            } else {
                None
            },
            closed,
        };
        let mut built: Vec<Built> = Vec::new();
        // A layout record shows the rows only, each committed by its own command.
        if let Some(rows) = crate::output::layout_edit::layout_rows(q, kind, &targets) {
            return SheetSection {
                kind: name.to_owned(),
                targets,
                rows,
                port: None,
            };
        }
        let mut listed: Vec<&str> = Vec::new();
        // A potential without a definition has the rows below alone.
        let open_potential = kind == Kind::PotentialDef && jsons.len() < targets.len();
        for spec in catalogue
            .iter()
            .filter(|s| !open_potential && !s.path.contains('.') && !s.path.contains("[]"))
        {
            if crate::output::fields::FIXED_SETTINGS
                .iter()
                .any(|f| spec.path == format!("settings.{f}"))
            {
                continue;
            }
            listed.push(spec.path.as_str());
            // The line kind is a row of fluid lines only, and on them it stands for the kind's JSON.
            // A fluid line shows the fluid rows only, none of a wire's (its number, the
            // wire overrides; below, the derived wire rows). A wire's number is its one derived Wire number row.
            if kind == Kind::Connection
                && ((crate::output::fields::FLUID_LINE_PATHS.contains(&spec.path.as_str()) && !fluid_lines)
                    || crate::output::fields::FITTING_PATHS.contains(&spec.path.as_str())
                    || spec.path == "number"
                    || (["kind", "overrides"].contains(&spec.path.as_str()) && fluid_lines))
            {
                continue;
            }
            // A junction of wires has no part.
            if kind == Kind::Junction
                && spec.path == crate::output::fields::TEE_FITTING
                && !targets.iter().all(|t| is_tee(q, Id::from_uuid(*t)))
            {
                continue;
            }
            // Of a medium the sheet shows what a person can set, and no member that only a command writes.
            if kind == Kind::Medium && spec.path != "id" && !spec.route.is_editable() {
                continue;
            }
            // The part of an actuator's sensors is a cell of the Actuator table only.
            if kind == Kind::Device && spec.path == crate::output::fields::SENSOR_PART {
                continue;
            }
            scx.emit(spec, &spec.path, 0, &mut built);
        }
        scx.emit_unlisted("", &listed, Category::Extra, 0, &mut built);
        if kind == Kind::PotentialDef {
            built.retain(|b| !super::potential_rows::OWN_ROWS.contains(&b.row.path.as_str()));
            built.splice(0..0, super::potential_rows::potential_rows(q, cx, &targets));
        }
        if kind == Kind::Connection
            && let [c] = targets.as_slice()
        {
            route_in_cells(q, Id::from_uuid(*c), &mut built);
        }
        if kind == Kind::Function {
            part_function_row(q, cx, &targets, &mut built);
            bus_address_in_words(&mut built);
        }
        if matches!(kind, Kind::Device | Kind::Function) {
            added_numbers_read_only(&mut built);
        }
        if kind == Kind::Device {
            part_uses_in_words(q, &targets, &mut built);
            terminal_levels_in_words(q, &targets, &mut built);
            module_use_in_words(q, &targets, &mut built);
            plc_slot_in_words(q, cx, &targets, &mut built);
            strip_accessories_in_words(q, &targets, &mut built);
            super::fluid_rows::followed_function_text(q, cx, &targets, &mut built);
        }
        plc_addresses_in_words(q, cx, kind, &targets, &mut built);
        drop_members_of_typed_rows(cx, kind.name(), &mut built);
        if kind == Kind::PlcConfigProject && targets.len() == 1 {
            profile_chooser(q, &mut built);
        }
        if (generated.is_none() || kind != Kind::ReportBlock) && !fluid_lines {
            built.extend(self.derived_rows(q, cx, kind, &targets, &jsons));
        }
        // A wire's ends show once, in their sections From end and To end (doc 13 §4.5): the stored members of the
        // connection that holds them are not shown again.
        if kind == Kind::Connection {
            built.retain(|b| {
                b.derived
                    || !(b.row.path.starts_with("overrides.end_a")
                        || b.row.path.starts_with("overrides.end_b"))
            });
        }
        if kind == Kind::Page {
            super::page_rows::page_number_as_printed(&mut built);
        }
        if kind == Kind::Junction {
            junction_links(&mut built);
        }
        // A workshop setting that is not set shows the value that applies, as the project's default.
        if kind == Kind::Project {
            workshop_defaults(cx, &mut built);
            label_file_row(q, &mut built);
            company_notice_row(q, cx, &mut built);
            company_name_row(q, cx, &mut built);
            company_logo_row(q, &mut built);
            sets_edited_elsewhere(&mut built);
        }
        // A valve's position is its derived row, not the stored member a second time; an aspect's structure row (with
        // Override and Reset) stands for its stored member likewise, so two rows never share a label.
        if built.iter().any(|b| b.row.key == "device/derived.position") {
            built.retain(|b| b.row.key != "device/position");
        }
        // A cable's gland likewise: its Gland row in words, not the stored part reference.
        if built.iter().any(|b| b.row.key == "device/derived.gland") {
            built.retain(|b| b.row.key != "device/gland");
        }
        // A device's technical values are its rows of their own (`device/derived.tech.<key>`), never the stored list as
        // raw data, whatever the selection.
        if kind == Kind::Device {
            built.retain(|b| b.derived || !b.row.path.starts_with("tech_data"));
        }
        if kind == Kind::Device || kind == Kind::Page {
            let derived: BTreeSet<String> = built
                .iter()
                .filter(|b| b.derived && b.row.path.starts_with("structure."))
                .map(|b| b.row.path.clone())
                .collect();
            built.retain(|b| b.derived || !derived.contains(&b.row.path));
        }
        if kind == Kind::Section || kind == Kind::Page {
            built.retain(|b| {
                !b.row.path.starts_with("structure.")
                    || matches!(b.row.path.as_str(), "structure.function" | "structure.location")
                    || b.row.value != RowValue::Absent
            });
        }
        if fluid_lines {
            tube_length_estimate(q, cx, &targets, &mut built);
            built.extend(fluid_line_rows(q, cx, &targets));
        }
        // A generated page shows its Kind, as a drawn page does: the page type `report`.
        if let (Kind::ReportBlock, Some(block)) = (kind, generated) {
            built.push(derived(DerivedRow {
                kind: "report_block",
                name: "kind",
                label: text!("field-word-kind").into(),
                partner: None,
                category: Category::Identity,
                ty: FieldType::Enum {
                    options: vec!["report".to_owned()],
                },
                value: RowValue::One {
                    json: Value::String("report".to_owned()),
                    text: "report".to_owned(),
                },
                provenance: Provenance::Generated {
                    block: block_words(block),
                },
                actions: Vec::new(),
            }));
        }
        // A block's printed columns in words, the report's own column names ("Pos, DT, Qty, …"), and each row of its
        // own as its column names with their texts ("Terminal 3; Side 1 (clamp a) spare", doc 09 §3.8).
        if kind == Kind::ReportBlock
            && let [block] = targets.as_slice()
            && let Some(b) = q.report_blocks().get(Id::from_uuid(*block))
            && let ew_schema::ReportSource::Kind(k) = &b.source
            && let Some(def) = ew_reports::Registry::builtin().get(k)
        {
            let defs = def.columns();
            let word = |key: &str| {
                ew_reports::column_of(&defs, key).map_or_else(
                    || key.to_owned(),
                    |i| crate::output::view::neutral(&defs[i].label),
                )
            };
            let mut in_words = |key: &str, words: String| {
                if let Some(row) = built.iter_mut().find(|r| r.row.key == key)
                    && let RowValue::One { text, .. } = &mut row.row.value
                {
                    *text = words;
                }
            };
            let columns: Vec<String> = b.columns.iter().map(|c| word(&c.key)).collect();
            in_words("report_block/columns", columns.join(", "));
            for (i, added) in b.added_rows.iter().enumerate() {
                let cells: Vec<String> = added
                    .cells
                    .iter()
                    .map(|(key, text)| format!("{} {}", word(key), crate::output::view::neutral(text)))
                    .collect();
                in_words(&format!("report_block/added_rows[{i}].cells"), cells.join("; "));
            }
        }
        // A panel layout page's Surface view rows.
        if kind == Kind::Page
            && let [page] = targets.as_slice()
        {
            built.extend(
                crate::output::layout_edit::surface_view_rows(q, Id::from_uuid(*page))
                    .into_iter()
                    .map(|row| Built { row, derived: true }),
            );
        }
        // Category order, derived rows first in their category, else catalogue order (a stable sort).
        built.sort_by_key(|b| (b.row.category, !b.derived));
        if kind == Kind::Device {
            terminal_rows(q, cx, &targets, &mut built);
        }
        SheetSection {
            kind: name.to_owned(),
            targets,
            rows: built.into_iter().map(|b| b.row).collect(),
            port: None,
        }
    }

    /// The derived rows of a section.
    fn derived_rows(
        &self,
        q: &Q,
        cx: &SheetCx<'_>,
        kind: Kind,
        targets: &[Uuid],
        jsons: &[Value],
    ) -> Vec<Built> {
        // The Signal group of a channel, a terminal or a device, a wire or a core on the way of a traced signal.
        let one = |k: Kind| match targets {
            [one] if k == kind => Some(*one),
            _ => None,
        };
        let signal = |word: &str| {
            super::signal_rows::signal_rows(
                q,
                word,
                one(Kind::Device).map(Id::from_uuid),
                one(Kind::Connection).map(Id::from_uuid),
                one(Kind::Channel).map(Id::from_uuid),
            )
        };
        match kind {
            Kind::Device => {
                let mut out = Self::derived_rows_of_device(q, cx, targets);
                out.extend(signal("device"));
                out
            }
            Kind::Connection => {
                let mut out = Self::derived_rows_of_connection(q, cx, targets);
                out.extend(signal("connection"));
                out
            }
            Kind::Channel => signal("channel"),
            Kind::Page => Self::derived_rows_of_page(q, cx, targets, jsons),
            Kind::Representation => Self::derived_rows_of_representation(q, cx, targets),
            // A network port's sockets; an interruption point's potential, as a wire's.
            Kind::Function => {
                let ends: Vec<Vec<EndpointKey>> =
                    targets.iter().map(|f| ip_ends(q, Id::from_uuid(*f))).collect();
                let mut out = if ends.iter().any(Vec::is_empty) {
                    super::bus_rows::sockets_row(q, targets).into_iter().collect()
                } else {
                    let mut out = vec![potential_row(q, cx, "function", &ends)];
                    // A marked supply point: where it comes from, the place and the device there, each changed in
                    // its row (`ip.supply_in`, its group with it).
                    if let [one] = targets
                        && let Some((place, device)) = self.supply_source(*one)
                    {
                        // The locations as they print, in the one order of the structure, the Project structure
                        // panel's.
                        let places: Vec<String> =
                            (self.structure_nodes(ew_rds::Aspect::Location).into_iter())
                                .map(|row| row.designation)
                                .collect();
                        for (name, label, text, ty) in [
                            (
                                "supply_place",
                                text!("field-function-derived-supply-place"),
                                place,
                                FieldType::Enum { options: places },
                            ),
                            (
                                "supply_device",
                                text!("field-function-derived-supply-device"),
                                device,
                                FieldType::Text,
                            ),
                        ] {
                            let route = EditRoute::Command {
                                command: MarkSupplyIn::NAME.to_owned(),
                            };
                            out.push(derived(DerivedRow {
                                kind: "function",
                                name,
                                label: label.into(),
                                partner: Some((&format!("derived.{name}"), route, false)),
                                category: Category::Structure,
                                ty,
                                value: RowValue::One {
                                    json: Value::String(text.clone()),
                                    text,
                                },
                                provenance: Provenance::Authored,
                                actions: vec![RowAction::Edit],
                            }));
                        }
                    }
                    out
                };
                if let [func_uuid] = targets {
                    let func_id = Id::from_uuid(*func_uuid);
                    if let Some(func) = q.functions().get(func_id)
                        && !matches!(func.kind, ew_schema::FunctionKind::Ip(_))
                    {
                        let device_tag = func
                            .device
                            .map(|d| super::device_tag_text(q, d))
                            .unwrap_or_default();
                        for (cp_order, cp) in q.get::<ew_derive::FunctionCps>(func_id).iter().enumerate() {
                            let label = ew_derive::cp_label(
                                q,
                                ew_derive::CpRef {
                                    function: func_id,
                                    idx: cp.idx,
                                },
                            );
                            let base = super::base_cp_designation(q, func_id, cp.idx)
                                .unwrap_or_else(|| cp.designation.clone());
                            let has_desig_override = func
                                .cp_overrides
                                .iter()
                                .any(|o| o.idx == cp.idx && o.designation.is_some());
                            let dup = func
                                .device
                                .and_then(|d| super::duplicate_cp_host(q, d, func_id, &cp.designation));
                            let provenance = if has_desig_override {
                                Provenance::Overridden {
                                    note: text!("via-cp-override", base.clone()),
                                }
                            } else {
                                Provenance::Derived {
                                    via: text!("via-function-definition"),
                                }
                            };
                            let mut actions = vec![RowAction::Edit];
                            if has_desig_override {
                                actions.push(RowAction::Reset);
                            }
                            let mut built = derived(DerivedRow {
                                kind: "function",
                                name: &format!("cp[{}]", cp.idx),
                                // "Pin 1"; a port's own section names them by their field ([`Session::property_sheet`]).
                                label: super::device_rows::pin_label(cp_order + 1, None),
                                partner: Some((
                                    &format!("derived.cp[{}]", cp.idx),
                                    EditRoute::Command {
                                        command: SetFields::NAME.to_owned(),
                                    },
                                    false,
                                )),
                                category: Category::ConnectionPoints,
                                ty: FieldType::Ident,
                                value: RowValue::One {
                                    text: cp.designation.clone(),
                                    json: serde_json::json!({
                                        "label": label,
                                        "function": func_uuid.to_string(),
                                        "idx": cp.idx,
                                        "designation": cp.designation,
                                        "default": base,
                                        "overridden": has_desig_override,
                                        "unused": cp.unused,
                                    }),
                                },
                                provenance,
                                actions,
                            });
                            built.row.note =
                                dup.map(|other| text!("props-cp-duplicate", device_tag.clone(), other));
                            out.push(built);
                        }
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// The edit route of a derived row's partner field `path` on a record of `kind`.
    pub(super) fn editable(kind: Kind, path: &str) -> EditRoute {
        let exposure = |n: &str| {
            ew_commands::CommandRegistry::builtin()
                .get(n)
                .map(|e| e.meta().exposure)
        };
        route_of(kind.name(), path, &exposure)
    }
}
