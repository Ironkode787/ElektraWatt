// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `part.edit_copy` (`EditPartCopy`): the sheet's command, always previewed.

use std::collections::BTreeSet;

use ew_ids::{Id, Uuid, v5};
use ew_model::LINKS;
#[cfg(test)]
use ew_model::LinkDecl;
use ew_schema::{
    Connection, Device, Kind, LibCopy, LibDocument, Manufacturer, Part, PotentialDef, TechValue,
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::assign::embed_closure;
use crate::commands::library::check_web_addresses;
use crate::commands::library_update::{
    apply_remap, drawn_before, drop_gone_overrides, follow_drawn_cps, pin_moves,
};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use ew_format::library_copy_hash;
use ew_l10n::Text;

/// The order units a part takes.
const UNITS: [&str; 3] = ["piece", "m", "set"];

/// `part.edit_copy` (`EditPartCopy`): edits a part copy the project holds, in one undo step. Always previewed
/// (`Bulk`).
///
/// The copy is written in place, whatever library it came from: the same copy ID and item ID, the item replaced, the
/// version one patch higher (`ew_schema::next_patch`; one that has no next patch stays as it is) and `sha256`
/// recomputed. So everything that names the part, by its copy (a device, a strip, a wire, a placement) or by its library
/// and item (another part's accessory, a cabinet's mounting plate), has the edited part.
///
/// `part` is the edited part item (its members, without the copy metadata): any member may differ from the copy's, so
/// a part of the project's own is corrected whole (doc 07 §5.4). The devices that use the copy take the new connection
/// points; a bus port a function carries keeps its value, N5. `copies` carries library documents the edit names that
/// the project lacks (a manufacturer), embedded as `part.assign` embeds its closure.
///
/// Rejected, with the pointer: `/copy` not a part copy the project holds; `/part` not a part item;
/// `/part/manufacturer` missing, or a changed reference to a manufacturer copy
/// the project does not hold and `copies` does not carry; `/part/part_number` empty; `/part/unit` not `piece`, `m` or
/// `set`; `/part/tech_data/<i>` not a technical value, or a key given twice; `/part/accessories/<i>` a part the project does
/// not hold (nor `copies` carries) or a wire, ferrule or marker; `/part/variants/<i>` a variant without its own part
/// number, order number or description; `/copies/<i>` as `library.embed` refuses, or another
/// version of a held copy. The whole command is refused when the item equals the copy's ("the part is unchanged"). Bulk. Outcome: the edited copy.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditPartCopy {
    /// The part copy to edit.
    #[schemars(with = "UuidS")]
    pub copy: Id<Part>,
    /// The edited part item: the part's members, without the copy metadata.
    pub part: Value,
    /// Library documents to embed (`lib/` JSON form): a manufacturer the project lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// The drawn boxes of the part that its new layout draws anew (its box arranged, doc 07 §5.6), each as `box.reshape`
    /// takes it, after the part and its boxes' pins are in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redraw: Vec<crate::commands::ReshapeBox>,
}

fn bad(at: impl Into<String>, message: Text) -> CmdError {
    CmdError::invalid_params(EditPartCopy::NAME, at, message)
}

/// The edited item of `raw`, with the checks at their pointers; the technical data are put into key order.
fn read_part(raw: &Value) -> Result<Part, CmdError> {
    let mut raw = raw.clone();
    // An item of an earlier version's command log holds a list of contacts; the step knows a part by its `$k`, which
    // an item lacks.
    if let Value::Object(map) = &mut raw
        && !map.contains_key("$k")
    {
        map.insert("$k".into(), Kind::Part.name().into());
        ew_format::drop_part_contacts(&mut raw);
        raw.as_object_mut().and_then(|map| map.remove("$k"));
    }
    let Value::Object(mut map) = raw else {
        return Err(bad("/part", text!("refusal-part-edit-not-object")));
    };
    if map.get("manufacturer").is_none_or(Value::is_null) {
        return Err(bad(
            "/part/manufacturer",
            text!("refusal-part-edit-no-manufacturer"),
        ));
    }
    if map
        .get("part_number")
        .is_none_or(|v| v.as_str().is_some_and(|s| s.trim().is_empty()))
    {
        return Err(bad("/part/part_number", text!("refusal-part-edit-no-number")));
    }
    if let Some(unit) = map.get("unit") {
        if !unit.as_str().is_some_and(|u| UNITS.contains(&u)) {
            return Err(bad("/part/unit", text!("refusal-part-edit-unit")));
        }
    }
    if let Some(list) = map.get("tech_data") {
        let Value::Array(items) = list else {
            return Err(bad("/part/tech_data", text!("refusal-part-edit-tech-data-list")));
        };
        let mut seen = BTreeSet::new();
        let mut values = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let v: TechValue = serde_json::from_value(item.clone()).map_err(|e| {
                bad(
                    format!("/part/tech_data/{i}"),
                    text!("refusal-part-edit-tech-value", crate::error::serde_error_text(&e)),
                )
            })?;
            if !seen.insert(v.key.as_str().to_owned()) {
                return Err(bad(
                    format!("/part/tech_data/{i}"),
                    text!("refusal-part-edit-tech-twice", v.key.as_str()),
                ));
            }
            values.push(v);
        }
        let sorted = ew_schema::KeyedList::from_vec(values).map_err(|e| {
            bad(
                "/part/tech_data",
                text!("refusal-params-detail", crate::error::schema_error_text(&e)),
            )
        })?;
        if sorted.is_empty() {
            map.remove("tech_data");
        } else {
            map.insert(
                "tech_data".into(),
                serde_json::to_value(&sorted).map_err(|e| {
                    bad(
                        "/part/tech_data",
                        text!("refusal-params-detail", crate::error::serde_error_text(&e)),
                    )
                })?,
            );
        }
    }
    serde_json::from_value(Value::Object(map)).map_err(|e| {
        bad(
            "/part",
            text!("refusal-part-edit-not-part", crate::error::serde_error_text(&e)),
        )
    })
}

/// Replaces the string `from` by `to` at the dotted `path` of `v` (`parts[].part.copy`: `[]` walks every element of
/// an array member); whether anything changed.
fn repoint_at(v: &mut Value, path: &[&str], from: &str, to: &str) -> bool {
    let Some((head, rest)) = path.split_first() else {
        if v.as_str() == Some(from) {
            *v = Value::String(to.to_owned());
            return true;
        }
        return false;
    };
    let (name, each) = match head.strip_suffix("[]") {
        Some(n) => (n, true),
        None => (*head, false),
    };
    let Some(member) = v.get_mut(name) else {
        return false;
    };
    if each {
        let Some(items) = member.as_array_mut() else {
            return false;
        };
        let mut changed = false;
        for item in items {
            changed |= repoint_at(item, rest, from, to);
        }
        changed
    } else {
        repoint_at(member, rest, from, to)
    }
}

/// Re-points the references at the dotted `field` (a link's field) from `from` to `to` on every record of kind `T`.
fn repoint_kind<T>(tx: &mut TxBuilder<'_>, field: &str, from: Id<Part>, to: Id<Part>) -> Result<(), CmdError>
where
    T: ew_model::Entity + Serialize + DeserializeOwned,
{
    let path: Vec<&str> = field.split('.').collect();
    let (from, to) = (from.to_string(), to.to_string());
    for row in tx.iter::<T>() {
        let mut v = serde_json::to_value(&*row).map_err(|e| CmdError::internal(e.to_string()))?;
        if repoint_at(&mut v, &path, &from, &to) {
            let record: T = serde_json::from_value(v).map_err(|e| CmdError::internal(e.to_string()))?;
            tx.put(record);
        }
    }
    Ok(())
}

/// Each use of the part copy `copy`, as the link that names it and the record that holds the link: what
/// `repoint_part_copy` moves, but the placements.
pub fn part_copy_uses(
    model: &ew_model::Model,
    copy: Id<Part>,
) -> Vec<(&'static ew_model::LinkDecl, ew_model::AnyKey)> {
    let mut uses = model.referrers(&(Kind::Part, copy.cast()));
    uses.retain(|(link, _)| !link.lib_ref);
    uses
}

/// Whether anything of the project names the part copy `copy`: a use of it ([`part_copy_uses`]), a device's choice about
/// it, or another part that comes with it.
pub fn part_copy_named(model: &ew_model::Model, copy: Id<Part>) -> bool {
    !model.referrers(&(Kind::Part, copy.cast())).is_empty()
}

/// What a library reference names, as [`each_lib_ref`] writes it: the library, the item and its version.
pub type LibRefTo = (Uuid, Uuid, String);

/// Every library reference of `value` (a part's, a symbol's or a function definition's `lib/` JSON form, its maker and
/// its `meta` aside), found by its shape: `to` is asked with the library and the item each names, and where it answers,
/// the reference names that item instead, any version compatible with the one given.
///
/// # Errors
///
/// What `to` answers; the walk ends there.
pub fn each_lib_ref<E>(
    value: &mut Value,
    to: &mut impl FnMut(Uuid, Uuid) -> Result<Option<LibRefTo>, E>,
) -> Result<(), E> {
    match value {
        Value::Object(m) => {
            let uuid = |k: &str| {
                m.get(k)
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<Uuid>().ok())
            };
            if let (Some(library), Some(item), Some(_)) =
                (uuid("library"), uuid("item"), m.get("version_req"))
            {
                if let Some((library, item, version)) = to(library, item)? {
                    let minor = version.split('.').take(2).collect::<Vec<_>>().join(".");
                    m.insert("library".into(), Value::String(library.to_string()));
                    m.insert("item".into(), Value::String(item.to_string()));
                    m.insert("version_req".into(), Value::String(format!("^{minor}")));
                }
                return Ok(());
            }
            for (k, v) in m.iter_mut() {
                if k != "manufacturer" && k != "meta" {
                    each_lib_ref(v, to)?;
                }
            }
        }
        Value::Array(items) => {
            for v in items {
                each_lib_ref(v, to)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Moves every name the project has for the part copy `from` to `to`, the same item under another library: a device's
/// choice about an accessory (one it has already about `to` stays, as `device.join` keeps one per accessory), and each
/// reference to it in a part copy the project holds, whose hash follows; its version stays.
fn rename_part_copy(
    tx: &mut TxBuilder<'_>,
    from: &LibCopy<Part>,
    to: &LibCopy<Part>,
) -> Result<(), CmdError> {
    let both = |d: &Device| {
        [from.id, to.id]
            .iter()
            .all(|c| d.accessory_choices.iter().any(|x| x.of == *c))
    };
    for id in (tx.iter::<Device>().iter())
        .filter(|d| both(d))
        .map(|d| d.id)
        .collect::<Vec<_>>()
    {
        tx.update::<Device>(id, |d| d.accessory_choices.retain(|c| c.of != from.id))?;
    }
    repoint_kind::<Device>(tx, "accessory_choices[].of", from.id, to.id)?;
    let old = (from.library_id.as_uuid(), from.item_id.as_uuid());
    let new = (to.library_id.as_uuid(), to.item_id.as_uuid(), to.version.clone());
    for held in tx.iter::<LibCopy<Part>>() {
        let mut item = serde_json::to_value(&held.item).map_err(|e| CmdError::internal(e.to_string()))?;
        let mut named = false;
        each_lib_ref(&mut item, &mut |library, item| {
            let it = (library, item) == old;
            named |= it;
            Ok::<_, CmdError>(it.then(|| new.clone()))
        })?;
        if named {
            let mut copy = (*held).clone();
            copy.item = serde_json::from_value(item).map_err(|e| CmdError::internal(e.to_string()))?;
            copy.sha256 = hash(&copy)?;
            tx.put(copy);
        }
    }
    Ok(())
}

/// Re-points every reference to the part copy `from` to the copy `to`: each part-copy link of the link table
/// (`ew_model::LINKS`: the part uses with their variants, a strip accessory's part, an assembly configuration's part, a
/// connection's `overrides.wire_part`, a potential definition's `props.wire_part`, a carrier's part) and a placement's
/// `part` (the part use it realises). Only the copy changes: what each use chose stays. Where both are one item under two
/// libraries (Keep in my parts), all that names the part moves as well ([`rename_part_copy`]); another item takes the
/// uses alone.
pub(crate) fn repoint_part_copy(
    tx: &mut TxBuilder<'_>,
    from: Id<Part>,
    to: Id<Part>,
) -> Result<(), CmdError> {
    for link in LINKS.iter().filter(|l| l.to == Kind::Part && !l.lib_ref) {
        match link.from {
            Kind::Device => repoint_kind::<Device>(tx, link.field, from, to)?,
            Kind::Connection => repoint_kind::<Connection>(tx, link.field, from, to)?,
            Kind::PotentialDef => repoint_kind::<PotentialDef>(tx, link.field, from, to)?,
            Kind::Carrier => repoint_kind::<ew_schema::Carrier>(tx, link.field, from, to)?,
            Kind::Function => repoint_kind::<ew_schema::Function>(tx, link.field, from, to)?,
            Kind::Junction => repoint_kind::<ew_schema::Junction>(tx, link.field, from, to)?,
            Kind::Medium => repoint_kind::<ew_schema::Medium>(tx, link.field, from, to)?,
            Kind::Project => {
                let path: Vec<&str> = link.field.split('.').collect();
                let mut v =
                    serde_json::to_value(&*tx.project()).map_err(|e| CmdError::internal(e.to_string()))?;
                if repoint_at(&mut v, &path, &from.to_string(), &to.to_string()) {
                    let project = serde_json::from_value(v).map_err(|e| CmdError::internal(e.to_string()))?;
                    tx.set_project(project)?;
                }
            }
            other => {
                return Err(CmdError::internal(format!(
                    "a part copy's uses are not re-pointed along the part-copy link {other}.{}",
                    link.field
                )));
            }
        }
    }
    // A placement names the part use it realises by its copy (not a link); it follows the use, as a replaced part
    // follows in `part.assign`.
    repoint_kind::<ew_schema::Placement>(tx, "part.copy", from, to)?;
    let held =
        |id| (tx.get::<LibCopy<Part>>(id)).ok_or_else(|| CmdError::internal("a part copy that is held"));
    let (old, new) = (held(from)?, held(to)?);
    let same = old.item_id == new.item_id;
    if same {
        rename_part_copy(tx, &old, &new)?;
    }
    // A use or a name at a path that does not match its record's form would stay on the old copy: refused in words,
    // never left behind.
    let model = tx.planning_model()?;
    if (same && part_copy_named(model, from)) || !part_copy_uses(model, from).is_empty() {
        return tx.reject(text!("refusal-part-use-unmoved"));
    }
    Ok(())
}

/// Whether [`repoint_part_copy`] follows a part-copy link of the link table: `true` for the kinds it calls
/// [`repoint_kind`] with. A link from another kind fails `part_copy_links_are_all_repointed`.
#[cfg(test)]
fn repointed_link(link: &LinkDecl) -> bool {
    matches!(
        link.from,
        Kind::Device
            | Kind::Connection
            | Kind::PotentialDef
            | Kind::Carrier
            | Kind::Function
            | Kind::Junction
            | Kind::Medium
            | Kind::Project
    )
}

impl Command for EditPartCopy {
    const NAME: &'static str = "part.edit_copy";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let Some(held) = tx.get::<LibCopy<Part>>(self.copy) else {
            return Err(bad(
                "/copy",
                text!("refusal-part-edit-copy-missing", self.copy.to_string()),
            ));
        };
        // A starter part is never changed (doc 07 §5.8): a person makes his own from it.
        if held.library_id.as_uuid() == ew_schema::starter::parts_library() {
            return Err(bad("/copy", text!("refusal-part-edit-starter")));
        }
        let part = read_part(&self.part)?;
        check_web_addresses(Self::NAME, "/part", &part)?;
        embed_closure(Self::NAME, tx, &self.copies)?;
        // What a part brings with it is a part the project holds (embedded with it), and never one a wire consumes:
        // the consumables count those (doc 07 §2.5).
        for (i, a) in part.accessories.iter().enumerate() {
            let id: Id<Part> = ew_derive::accessory_copy(a);
            let Some(copy) = tx.get::<LibCopy<Part>>(id) else {
                return Err(bad(
                    format!("/part/accessories/{i}"),
                    text!("refusal-part-edit-accessory-missing", (i + 1).to_string()),
                ));
            };
            if copy.item.kind.is_consumable() {
                return Err(bad(
                    format!("/part/accessories/{i}"),
                    text!("refusal-part-edit-accessory-kind", copy.item.part_number.as_str()),
                ));
            }
        }
        let mfr = &part.manufacturer;
        let mfr_changed =
            mfr.library != held.item.manufacturer.library || mfr.item != held.item.manufacturer.item;
        if mfr_changed {
            let id: Id<Manufacturer> = v5::lib_copy_id(mfr.library.as_uuid(), mfr.item.as_uuid());
            if !tx.exists::<LibCopy<Manufacturer>>(id) {
                return Err(bad(
                    "/part/manufacturer",
                    text!(
                        "refusal-part-edit-manufacturer-missing",
                        mfr.library.to_string(),
                        mfr.item.to_string()
                    ),
                ));
            }
        }
        if part == held.item {
            return tx.reject(text!("refusal-part-edit-unchanged"));
        }
        // A pin the correction numbers again keeps what is connected to it, the patterns paired by designation, a
        // renamed pin by position, as `library.update` pairs them (a wire at L+ stayed at the pin that took L+'s
        // number); a pin it takes away while something is connected to it is refused in words.
        let mut out = super::library_update::PinMoveOut::default();
        let corrected = LibDocument::Part(LibCopy {
            item: part.clone(),
            ..(*held).clone()
        });
        pin_moves(
            tx,
            &LibDocument::Part((*held).clone()),
            &corrected,
            &std::collections::BTreeMap::new(),
            &mut out,
        )?;
        if !out.blocked.is_empty() {
            return tx.reject(text!(
                "refusal-part-edit-blocked",
                crate::words::list(out.blocked)
            ));
        }
        let drawn = drawn_before(tx, &BTreeSet::new(), &out.remap);
        drop_gone_overrides(tx, &out.dropped)?;
        apply_remap(tx, &out.remap)?;
        let mut copy = (*held).clone();
        copy.item = part;
        copy.version = ew_schema::next_patch(&held.version).unwrap_or(copy.version);
        copy.sha256 = hash(&copy)?;
        tx.put(copy);
        for (f, entry) in &out.settled_entries {
            if tx
                .get::<ew_schema::Function>(*f)
                .is_some_and(|x| x.template_entry.is_none())
            {
                tx.update::<ew_schema::Function>(*f, |x| {
                    x.template_entry = u16::try_from(*entry).ok();
                })?;
            }
        }
        // The drawn boxes of its devices take the pins and sockets the part has now, each kept pin under its new
        // index.
        crate::commands::box_follow::follow_part_boxes(tx, self.copy, &out.remap, &out.dropped)?;
        crate::commands::box_follow::follow_bus_symbols(tx, self.copy)?;
        follow_drawn_cps(tx, drawn, &out.remap)?;
        for b in &self.redraw {
            b.run(tx)?;
        }
        super::library_update::say_renamed(tx, out.renamed, true);
        let mut notices = crate::commands::assign::restyled_wires(tx, true)?;
        notices.extend(crate::commands::layout::sizes_follow_parts(tx));
        Ok(Outcome {
            notices,
            ..Outcome::primary((Kind::Part, self.copy.cast()))
        })
    }
}

/// The `sha256` of a part copy's item (EW-CORE-014).
pub(super) fn hash(copy: &LibCopy<Part>) -> Result<ew_schema::Sha256, CmdError> {
    library_copy_hash(&LibDocument::Part(copy.clone()))
        .map(ew_schema::Sha256)
        .ok_or_else(|| CmdError::internal("a part copy has a hash"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repoint_walks_lists_and_members() {
        let mut v = json!({"parts": [{"part": {"copy": "a"}}, {"part": {"copy": "b"}}], "x": "a"});
        assert!(repoint_at(&mut v, &["parts[]", "part", "copy"], "a", "z"));
        assert_eq!(
            v,
            json!({"parts": [{"part": {"copy": "z"}}, {"part": {"copy": "b"}}], "x": "a"})
        );
        assert!(!repoint_at(&mut v, &["overrides", "wire_part", "copy"], "a", "z"));
    }

    /// A technical value that does not deserialise is refused with serde's sentence by key, so the
    /// window words it in its language; the struct serde names is the object it is.
    #[test]
    fn a_bad_technical_value_is_refused_by_key() {
        let raw = json!({"manufacturer": "x", "part_number": "P1", "tech_data": [5]});
        let Err(CmdError::InvalidParams { text, .. }) = read_part(&raw) else {
            panic!("a bad technical value is refused")
        };
        assert_eq!(
            text.english(),
            "not a technical value: this must be an object, not the whole number “5”"
        );
        match text.args() {
            [ew_l10n::TextArg::Text(t)] => assert_eq!(t.key(), "refusal-serde-invalid-type"),
            other => panic!("{other:?}"),
        }
    }

    /// Every part-copy link of the link table is one [`repoint_part_copy`] follows.
    #[test]
    fn part_copy_links_are_all_repointed() {
        let links: Vec<String> = LINKS
            .iter()
            .filter(|l| l.to == Kind::Part && !l.lib_ref)
            .map(LinkDecl::path)
            .collect();
        assert!(links.iter().any(|l| l == "device.parts[].part.copy"), "{links:?}");
        for l in LINKS.iter().filter(|l| l.to == Kind::Part && !l.lib_ref) {
            assert!(repointed_link(l), "{} is not re-pointed", l.path());
        }
    }
}
