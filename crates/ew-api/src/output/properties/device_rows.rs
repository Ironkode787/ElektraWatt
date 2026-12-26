// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device's derived rows: the tag, the structure per aspect, the main location and the connection
//! points.
//!
//! Not here: the provenance of the tag row (`properties.rs`); a connection's rows (`connection_rows.rs`).

use std::collections::BTreeSet;

use ew_commands::Command as _;
use ew_derive::{DeviceTag, MainRep, Q, ResolvedStructure, SlotSource, StructureOf, cp_label};
use ew_ids::{Id, Uuid};
use ew_rds::{Aspect, RdsSyntax};
use ew_schema::{Device, Kind};
use serde_json::Value;

use super::DerivedRow;
use super::context::{SheetCx, aspect_label, member_of_aspect};
use super::fluid_rows::{fluid_port_rows, source_medium_row};
use super::sections::{Built, derived, merge};
use super::{
    Provenance, RowAction, RowLabel, RowValue, device_tag_text, folio_of, main_location, tag_provenance,
};
use crate::Session;
use crate::commands::AttachChildren;
use crate::commands::{KindName, MoveTerminals, SetFields};
use crate::output::fields::{Category, DisplayCx as _, EditRoute, FieldReadOnly, FieldType};
use crate::part_editor::tech_text;

/// The gland of the cable `d` where it leaves a cabinet (the first cabinet by space order); `None` for a device that
/// is no cable leaving one.
pub(crate) fn cable_gland(q: &Q, d: Id<Device>) -> Option<ew_derive::layout::CableGland> {
    q.table::<ew_schema::LayoutSpace>().iter().find_map(|(space, _)| {
        q.get::<ew_derive::layout::CableGlands>(space)
            .iter()
            .find(|g| g.cable == d)
            .cloned()
    })
}

/// What the Gland row of a cable offers: the project's gland parts by their number, or none (the proposal again).
fn gland_choice(q: &Q) -> FieldType {
    let mut options: Vec<String> = (q.parts().iter())
        .filter(|(_, c)| c.item.sections.gland.is_some())
        .map(|(_, c)| c.item.part_number.as_str().to_owned())
        .collect();
    options.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
    options.dedup();
    FieldType::Optional(Box::new(FieldType::Enum { options }))
}

/// The Gland row's value of a cable's gland, on the cable's sheet and on its hole's: the gland's part number, and how
/// it is had in words the window renders (`None`: chosen for the cable; "proposed for 11 mm" where the program took it
/// by the cable's outer diameter; why there is none).
pub(crate) fn gland_part(q: &Q, g: &ew_derive::layout::CableGland) -> (String, Option<crate::Text>) {
    let mm = |n: ew_units::Nm| crate::output::layout_edit::mm_text(q, i128::from(n.0));
    match &g.part {
        Ok(p) if g.chosen => (ew_derive::printed_number(q, p), None),
        Ok(p) => (
            ew_derive::printed_number(q, p),
            Some(g.od.map_or_else(
                || text!("via-gland-proposed"),
                |od| text!("via-gland-proposed-for", mm(od)),
            )),
        ),
        Err(ew_derive::layout::NoGland::NoDiameter) => (String::new(), Some(text!("via-gland-no-diameter"))),
        Err(ew_derive::layout::NoGland::NoneSeals { od }) => {
            (String::new(), Some(text!("via-gland-none-seals", mm(*od))))
        }
        Err(ew_derive::layout::NoGland::PreAssembled) => {
            (String::new(), Some(text!("via-gland-pre-assembled")))
        }
    }
}

/// Why the cable `d` has no gland, in words with what to do (doc 12 §3.9): one that leaves a cabinet without a gland
/// part (its part gives no outer diameter, no gland of the stock seals it, or it is pre-assembled), one that stays inside its cabinet, one
/// with an end open or on a device without a location, one with no end in a cabinet; and of a gland chosen for it that
/// does not clamp it ([`ew_derive::layout::CableGland::misfit`]), both sizes. `None` for a cable with a gland that
/// does or that is not fitted, a device that is no cable, and a project without a cabinet.
pub(crate) fn no_gland_why(q: &Q, d: Id<Device>) -> Option<crate::Text> {
    (q.devices().get(d)?.aspects.cable.as_ref()).filter(|_| ew_derive::is_fitted(q, d))?;
    let tag = ew_derive::short_tag(q, d);
    if let Some(g) = cable_gland(q, d) {
        let mm = |n: ew_units::Nm| crate::output::layout_edit::mm_text(q, i128::from(n.0));
        if let Some((range, od)) = g.misfit(q) {
            return Some(text!(
                "gland-why-misfit",
                tag,
                mm(od),
                mm(range.clamp_min),
                mm(range.clamp_max)
            ));
        }
        return match g.part {
            Ok(_) => None,
            Err(ew_derive::layout::NoGland::NoDiameter) => Some(text!("gland-why-no-diameter", tag)),
            Err(ew_derive::layout::NoGland::NoneSeals { od }) => {
                Some(text!("gland-why-none-seals", tag, mm(od)))
            }
            Err(ew_derive::layout::NoGland::PreAssembled) => Some(text!("gland-why-pre-assembled", tag)),
        };
    }
    let spaces = q.table::<ew_schema::LayoutSpace>();
    if spaces.is_empty() {
        return None;
    }
    // The first cabinet an end of it lies in: there it stays inside, or an end of it is unfinished.
    for (_, space) in spaces.iter() {
        let Some(ends) = ew_derive::layout::cable_ends(q, space.location).get(&d).copied() else {
            continue;
        };
        if ends.inside {
            let at = ew_derive::layout::location_text(q, space.location);
            return Some(if ends.unfinished {
                text!("gland-why-unfinished", tag, at)
            } else {
                text!("gland-why-inside", tag, at)
            });
        }
    }
    Some(text!("gland-why-no-cabinet", tag))
}

pub(crate) fn variant_use(
    q: &Q,
    device: Id<Device>,
) -> Option<(
    usize,
    ew_schema::PartUse,
    std::sync::Arc<ew_schema::LibCopy<ew_schema::Part>>,
)> {
    let dev = q.devices().get(device)?;
    dev.parts.iter().enumerate().find_map(|(i, u)| {
        let copy = q.parts().get(u.part.copy)?;
        (!copy.item.variants.is_empty()).then(|| (i, u.clone(), copy.clone()))
    })
}

/// The words of a part's variant `key` in the Variant row: "Blue · EW-GEN-TRM-1-BU", its name in the language the
/// project's pages print ("Blauw" in a Dutch project), or the part's own number alone
/// (`None`, or a key the part does not hold, which EW-CORE-085 reports).
pub(crate) fn variant_label(q: &Q, part: &ew_schema::Part, key: Option<&str>) -> String {
    match key.and_then(|k| part.variant(k)) {
        Some(v) => format!(
            "{} · {}",
            Some(ew_derive::printed_text(q, &v.name))
                .filter(|n| !n.is_empty())
                .unwrap_or(v.key.as_str()),
            part.with_variant(Some(v.key.as_str())).part_number.as_str()
        ),
        None => part.part_number.as_str().to_owned(),
    }
}

/// The device's `parts` with the variant `text` given to its part use that has variants: one of the row's words, or a
/// variant's key; the part's own number (or an empty text) clears it. Refused in words for a device without such a
/// part and for a variant the part does not have. The Variant row of Properties and the strip editor's Variant cell
/// both write it (`fields.set` of `parts`).
pub(crate) fn variant_parts(q: &Q, device: Id<Device>, text: &str) -> Result<Value, crate::Text> {
    let Some((at, _, part)) = variant_use(q, device) else {
        return Err(text!("refusal-variant-no-part"));
    };
    let key = if text.is_empty() || text == variant_label(q, &part.item, None) {
        None
    } else {
        let found = part.item.variants.iter().find(|v| {
            v.key.as_str() == text
                || variant_label(q, &part.item, Some(v.key.as_str())) == text
                || v.name.neutral_or_first() == Some(text)
                || part.item.with_variant(Some(v.key.as_str())).part_number.as_str() == text
                || v.name.languages().any(|l| v.name.get(l) == Some(text))
        });
        match found {
            Some(v) => Some(v.key.as_str().to_owned()),
            None => {
                return Err(text!(
                    "refusal-variant-unknown",
                    part.item.part_number.as_str(),
                    text
                ));
            }
        }
    };
    let Some(dev) = q.devices().get(device) else {
        return Err(text!("refusal-variant-no-part"));
    };
    let mut uses = serde_json::to_value(&dev.parts).unwrap_or(Value::Null);
    match key {
        Some(k) => uses[at]["part"]["variant"] = Value::String(k),
        None => {
            if let Some(o) = uses[at]["part"].as_object_mut() {
                o.remove("variant");
            }
        }
    }
    Ok(uses)
}

/// One accessory row of a strip's Properties ([`strip_accessory_rows`]): the row's name (`accessory.<kind>`), the
/// accessory copy the declaration names, the part counted (empty: left off) and the parts it comes with.
pub(crate) type StripAccessoryRow = (String, Id<ew_schema::Part>, String, Vec<Id<ew_schema::Part>>);

/// The accessories of a strip its terminals' parts bring, one per kind (doc 07 §5, Properties ▸ Accessories): the
/// row's name (`accessory.<kind>`), the accessory copy the declaration names, the part counted (empty: left off) and
/// the parts it comes with.
pub(crate) fn strip_accessory_rows(q: &Q, strip: Id<Device>) -> Vec<StripAccessoryRow> {
    let Some(device) = q.devices().get(strip) else {
        return Vec::new();
    };
    // The row's name is the kind's own word (`end_plate`); a kind of a newer format has no row.
    let name = |kind: &Option<ew_schema::AccessoryKind>| match kind {
        Some(ew_schema::AccessoryKind::Unknown(_)) | None => None,
        Some(k) => serde_json::to_value(k)
            .ok()
            .and_then(|v| v.as_str().map(|w| format!("accessory.{w}"))),
    };
    let mut out: Vec<StripAccessoryRow> = Vec::new();
    let mut push = |row: StripAccessoryRow| {
        if !out.iter().any(|o| o.0 == row.0) {
            out.push(row);
        }
    };
    if let Some(b) = ew_derive::strip_bracket(q, device)
        && let Some(d) = &b.declared
        && let Some(n) = name(&d.kind)
    {
        push((n, d.of, ew_derive::printed_number(q, &b.part), vec![d.with]));
    }
    for a in ew_derive::strip_accessories(q, device) {
        if let Some(n) = name(&a.kind) {
            push((n, a.of, ew_derive::printed_number(q, &a.part), a.with.clone()));
        }
    }
    // Left off: a choice without a part, of an accessory its terminals' parts name.
    for c in device.accessory_choices.iter().filter(|c| c.part.is_none()) {
        let found = q.parts().iter().find_map(|(_, copy)| {
            copy.item
                .accessories
                .iter()
                .find(|a| ew_derive::accessory_copy(a) == c.of)
                .map(|a| (a.kind.clone(), copy.id))
        });
        if let Some((kind, from)) = found
            && let Some(n) = name(&kind)
        {
            push((n, c.of, String::new(), vec![from]));
        }
    }
    out
}

/// The Variant row's choices: the part's own number, then each variant's words.
pub(crate) fn variant_options(q: &Q, part: &ew_schema::Part) -> Vec<String> {
    std::iter::once(variant_label(q, part, None))
        .chain(
            part.variants
                .iter()
                .map(|v| variant_label(q, part, Some(v.key.as_str()))),
        )
        .collect()
}

/// One technical value of a device: its key, its text (`None` where neither the device nor its part gives one) and
/// where it comes from (the device's own, else its part's).
type TechValue = (String, Option<String>, Provenance);

/// The technical values of `device` (doc 07 §9.1 step 4): the values its part's kind declares
/// (`ew_derive::part_fields`), set or not, then every other its part or itself holds, each with its text (a quantity
/// with a decimal comma where `comma`) and where it comes from.
fn tech_values(q: &Q, device: Id<Device>, comma: bool) -> Vec<TechValue> {
    let Some(dev) = q.devices().get(device) else {
        return Vec::new();
    };
    let part = ew_derive::main_part(q, device);
    let mut keys: Vec<String> = part
        .iter()
        .flat_map(|p| {
            ew_derive::part_fields::PART_FIELDS
                .iter()
                .filter(|f| {
                    f.has
                        .holds(&p.item, &ew_derive::part_fields::Pieces::held(q, &p.item))
                })
                .filter_map(|f| f.path.strip_prefix("tech_data."))
        })
        .map(str::to_owned)
        .collect();
    // What it is drawn as may give a voltage or protect wires where its part does not say so.
    let output = "output_current".to_owned();
    if part.is_some() && !keys.contains(&output) && ew_derive::is_supply_device(q, device) {
        keys.push(output);
    }
    let rated = "rated_current".to_owned();
    if part.is_some() && !keys.contains(&rated) && ew_derive::is_protective_device(q, device) {
        keys.push(rated);
    }
    let of_part = part
        .as_ref()
        .map(|p| ew_derive::part_values(&p.item))
        .unwrap_or_default();
    let held: BTreeSet<String> = of_part
        .keys()
        .cloned()
        .chain(dev.tech_data.iter().map(|t| t.key.as_str().to_owned()))
        .filter(|k| !keys.contains(k))
        .collect();
    keys.extend(held);
    let shown = |v: &ew_schema::TechVal| match v {
        ew_schema::TechVal::Ident(_) => tech_text(v),
        _ if comma => ew_l10n::render::decimal_with_comma(&tech_text(v)),
        _ => tech_text(v),
    };
    keys.into_iter()
        .map(|key| {
            let own = dev.tech_data.iter().find(|t| t.key.as_str() == key);
            let of_part = part.as_ref().zip(of_part.get(&key));
            let (text, provenance) = match (own, of_part) {
                (Some(t), _) => (Some(shown(&t.value)), Provenance::Authored),
                (None, Some((p, v))) => (
                    Some(shown(v)),
                    Provenance::Inherited {
                        from: crate::Text::bare(p.item.part_number.as_str().to_owned()),
                    },
                ),
                (None, None) => (None, Provenance::Authored),
            };
            (key, text, provenance)
        })
        .collect()
}

/// The label of a connection point's row: its pin, with the kind of function it belongs to where the device has several
/// ("Pin 3", "Coil · pin 3").
pub(super) fn pin_label(pin: usize, function: Option<crate::Text>) -> RowLabel {
    match function {
        Some(kind) => text!("props-cp-pin-of", kind, pin.to_string()).into(),
        None => text!("props-cp-pin", pin.to_string()).into(),
    }
}

/// The label of a strip's accessory row (`accessory.<kind>`): the accessory kind's own word, which the end brackets'
/// row, standing for the pair at the strip's two ends, gives in the plural.
fn accessory_label(name: &str) -> RowLabel {
    let kind = name.strip_prefix("accessory.").unwrap_or(name);
    if kind == "end_clamp" {
        crate::output::accessory_kind_words(kind).into()
    } else {
        crate::output::accessory_kind_word(kind).into()
    }
}

/// The label of the technical value `key`: its word where the program has one, else the name the part's data gave it (an
/// open set).
fn tech_label(key: &str) -> RowLabel {
    ew_derive::part_fields::tech_word(key).into()
}

/// The technical rows of `devices` (`device/derived.tech.<key>`), see [`Session::derived_rows_of_device`]: the values
/// every one of them has a row for, in the first one's order, each one value where they agree, else "varies".
fn tech_rows(q: &Q, cx: &SheetCx<'_>, devices: &[Id<Device>]) -> Vec<Built> {
    let comma = cx.decimal_comma();
    let per_device: Vec<Vec<TechValue>> = devices.iter().map(|d| tech_values(q, *d, comma)).collect();
    let Some(first) = per_device.first() else {
        return Vec::new();
    };
    let ty = FieldType::Optional(Box::new(FieldType::Text));
    (first.iter())
        .map(|(key, ..)| key)
        .filter(|key| per_device.iter().all(|vs| vs.iter().any(|(k, ..)| k == *key)))
        .map(|key| {
            let per: Vec<(Option<Value>, Provenance)> = (per_device.iter())
                .filter_map(|vs| vs.iter().find(|(k, ..)| k == key))
                .map(|(_, text, provenance)| (text.clone().map(Value::String), provenance.clone()))
                .collect();
            let (value, provenance) = merge(cx, &ty, per);
            let name = format!("tech.{key}");
            let path = format!("derived.{name}");
            derived(DerivedRow {
                kind: "device",
                name: &name,
                label: tech_label(key),
                partner: Some((
                    &path,
                    EditRoute::Command {
                        command: SetFields::NAME.to_owned(),
                    },
                    false,
                )),
                category: Category::Part,
                ty: ty.clone(),
                value,
                provenance,
                actions: vec![RowAction::Edit],
            })
        })
        .collect()
}

/// The device's technical data with the value `key` typed as `text`, as `fields.set` of `tech_data` takes it: the value
/// in its place (a new one where its key sorts), an empty text or the part's own value taking the device's own value
/// out (its part's applies again): a device holds a value of its own only where it differs from its part's, so a
/// later part change is followed.
pub(crate) fn tech_data_with(
    s: &Session,
    q: &Q,
    device: Id<Device>,
    key: &str,
    text: &str,
) -> Result<Value, crate::Text> {
    let Some(dev) = q.devices().get(device) else {
        return Err(text!("refusal-tech-value-device"));
    };
    let mut list: Vec<ew_schema::TechValue> = dev.tech_data.iter().cloned().collect();
    let at = list.iter().position(|t| t.key.as_str() == key);
    // Read by the one rule of a part's field in Parts (`Session::tech_value`), then compared with the part's: 7.5 kW
    // typed where the part says 7500 W is the part's value.
    let value = match text.trim() {
        "" => None,
        typed => Some(
            s.tech_value(key, typed, Some(s.decimal_comma()))
                .map_err(|why| why.text(typed))?,
        ),
    };
    // The part's value read by the same rule, so that a part holding 500 mA where the field is in A compares as 0.5 A.
    let of_part = ew_derive::main_part(q, device).and_then(|p| {
        ew_derive::part_values(&p.item)
            .remove(key)
            .map(|v| s.tech_value(key, &tech_text(&v), None).unwrap_or(v))
    });
    match value.filter(|v| of_part.as_ref() != Some(v)) {
        None => {
            if let Some(i) = at {
                list.remove(i);
            }
        }
        Some(value) => match at {
            Some(i) => list[i].value = value,
            None => {
                list.push(ew_schema::TechValue {
                    // A key a script names (the window's rows name a device's or its part's keys): why it is none.
                    key: ew_mltext::Ident::from_input(key).map_err(|e| {
                        text!("refusal-tech-value", key.to_owned(), crate::ident_error_text(&e))
                    })?,
                    value,
                    extra: ew_schema::Extra::new(),
                });
                // A keyed list is stored in the order of its keys.
                list.sort_by(|a, b| a.key.cmp(&b.key));
            }
        },
    }
    Ok(serde_json::to_value(&list).expect("a list of technical values has a JSON form"))
}

impl Session {
    /// A device's derived rows: the tag, the structure per aspect, the main location and the connection points.
    pub(super) fn derived_rows_of_device(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Vec<Built> {
        let editable = |path: &str| Self::editable(Kind::Device, path);
        let mut out = Vec::new();
        let devices: Vec<Id<Device>> = targets.iter().map(|t| Id::from_uuid(*t)).collect();
        // The tag.
        let mut per = Vec::new();
        let mut products: BTreeSet<String> = BTreeSet::new();
        let mut all_frozen = true;
        let mut any_frozen = false;
        for d in &devices {
            let tag = q.get::<DeviceTag>(*d);
            // A device without a tag (an earth connection) shows none in its tag row; its chip says why.
            let untagged = tag
                .as_ref()
                .as_ref()
                .is_some_and(|t| t.source == ew_derive::TagSource::EarthConnection);
            let text = if untagged {
                String::new()
            } else {
                device_tag_text(q, *d)
            };
            let provenance = tag_provenance(q, *d, tag.as_ref().as_ref());
            if matches!(provenance, Provenance::Frozen { .. }) {
                any_frozen = true;
            } else {
                all_frozen = false;
            }
            products.insert(
                tag.as_ref()
                    .as_ref()
                    .map(|t| t.product.clone())
                    .unwrap_or_default(),
            );
            per.push((Some(Value::String(text)), provenance));
        }
        let (mut value, provenance) = merge(cx, &FieldType::Ident, per);
        // The value is the product designation (what Freeze writes), the text the displayed tag.
        if let (RowValue::One { json, .. }, [product]) =
            (&mut value, products.iter().collect::<Vec<_>>().as_slice())
        {
            *json = Value::String((*product).clone());
        }
        // One device's Tag field is typed into: an existing device's tag proposes Join,
        // another text freezes the typed tag (the partner write, as Override would).
        let mut actions = Vec::new();
        if devices.len() == 1 {
            actions.push(RowAction::Edit);
        }
        // A terminal's tag is its strip and its number, typed as both (doc 08 §6.11): it has none of its own to freeze.
        let terminal = devices
            .iter()
            .any(|d| q.devices().get(*d).is_some_and(|d| d.aspects.terminal.is_some()));
        if any_frozen && !terminal {
            actions.push(RowAction::Unfreeze);
        }
        // Freeze on several devices is one `fields.set_many` with each device's own product designation.
        if !all_frozen && !terminal {
            actions.push(RowAction::Freeze);
        }
        let partner = if terminal {
            let command = MoveTerminals::NAME.to_owned();
            ("derived.tag", EditRoute::Command { command }, false)
        } else {
            ("tag.frozen", editable("tag.frozen"), true)
        };
        out.push(derived(DerivedRow {
            kind: "device",
            name: "tag",
            label: text!("field-word-tag").into(),
            partner: Some(partner),
            category: Category::Identity,
            ty: FieldType::Ident,
            value,
            provenance,
            actions,
        }));
        // The structure, per aspect with a node on any target.
        let structures: Vec<std::sync::Arc<ResolvedStructure>> =
            devices.iter().map(|d| q.get::<StructureOf>(*d)).collect();
        let mut aspects: BTreeSet<Aspect> = structures.iter().flat_map(|s| s.slots.keys().copied()).collect();
        // Function and location, as on every section and page, are there on every device, set or not: the location
        // stands in the face's Key rows, so the function is what keeps the Structure topic on show where no node is.
        aspects.insert(Aspect::Function);
        aspects.insert(Aspect::Location);
        let mounted = devices.iter().all(|d| ew_derive::mount_of(q, *d).is_some());
        for aspect in aspects {
            let member = member_of_aspect(aspect);
            let mut per = Vec::new();
            let mut explicit = false;
            let mut inherited = false;
            for (d, s) in devices.iter().zip(&structures) {
                let Some(slot) = s.slots.get(&aspect) else {
                    per.push((None, Provenance::Authored));
                    continue;
                };
                let text = s.render_aspect(aspect, &RdsSyntax::default());
                let provenance = match slot.source {
                    SlotSource::Explicit => {
                        explicit = true;
                        Provenance::Authored
                    }
                    SlotSource::MainRepPage | SlotSource::Section => {
                        inherited = true;
                        let folio = (*q.get::<MainRep>(*d))
                            .and_then(|r| q.reps().get(r))
                            .and_then(|r| folio_of(q, r.page))
                            .unwrap_or_default();
                        Provenance::Inherited {
                            from: text!("via-page", folio),
                        }
                    }
                    SlotSource::Parent => {
                        inherited = true;
                        let from = ew_derive::structure_parent(q, *d)
                            .map(|p| device_tag_text(q, p))
                            .unwrap_or_default();
                        Provenance::Inherited {
                            from: crate::Text::bare(from),
                        }
                    }
                    // The structure box around the main representation (FR-PRJ-020).
                    SlotSource::StructureBox => {
                        inherited = true;
                        let folio = (*q.get::<MainRep>(*d))
                            .and_then(|r| q.reps().get(r))
                            .and_then(|r| folio_of(q, r.page))
                            .unwrap_or_default();
                        Provenance::Inherited {
                            from: text!("via-structure-box-on-page", folio),
                        }
                    }
                };
                per.push((Some(Value::String(text)), provenance));
            }
            let (value, provenance) = merge(cx, &FieldType::Text, per);
            // The row stands for its stored member: it is typed into as that member is. A sensor mounted on an
            // actuator has none (doc 11 §3.4 rule 14).
            let own = !mounted;
            let mut actions = Vec::new();
            if own {
                actions.push(RowAction::Edit);
            }
            if own && inherited {
                actions.push(RowAction::Override);
            }
            if own && explicit {
                actions.push(RowAction::Reset);
            }
            let path = format!("structure.{member}");
            let route = if own {
                editable(&path)
            } else {
                EditRoute::ReadOnly(FieldReadOnly::Narrowed {
                    why: text!("narrowed-mounted-sensor"),
                })
            };
            out.push(derived(DerivedRow {
                kind: "device",
                name: &format!("structure.{member}"),
                label: aspect_label(aspect, true).into(),
                partner: Some((&path, route, false)),
                category: Category::Structure,
                ty: FieldType::Slot,
                value,
                provenance,
                actions,
            }));
        }
        // A valve's position on its valve terminal (`assembly.attach` owns the member, so the
        // schema's own row under Structure is read-only): one Key row for valves and blanking plates, typed into to move
        // one to another position (`assembly.attach` through `Session::layout_edit`). Another child of a module with
        // valve positions (a supply plate) holds none: it has the row only while it has a number, to take it off.
        // Per device: its module with valve positions (if any) and its position there; `None` for no valve.
        type Seat = (Option<Id<Device>>, Option<u32>);
        let seats: Vec<Option<Seat>> = devices
            .iter()
            .map(|d| {
                // A PLC module stands in the row of modules, its slot its PLC group's (doc 10 §3.7).
                let dev = q.devices().get(*d).filter(|dev| !ew_derive::in_module_row(dev))?;
                let module = dev.parent.filter(|p| ew_derive::valve_positions(q, *p).is_some());
                let seated =
                    module.is_some() && (dev.position.is_some() || ew_derive::holds_valve_position(q, dev));
                (seated || ew_derive::device_fits_terminal(q, *d))
                    .then_some((module, module.and(dev.position)))
            })
            .collect();
        if !seats.is_empty() && seats.iter().all(Option::is_some) {
            let per: Vec<(Option<Value>, Provenance)> = seats
                .iter()
                .flatten()
                .map(|(module, position)| match module {
                    Some(m) => (
                        position.map(|p| Value::String(p.to_string())),
                        Provenance::Derived {
                            via: text!("via-child-of", device_tag_text(q, *m)),
                        },
                    ),
                    None => (
                        None,
                        Provenance::Derived {
                            via: text!("via-no-terminal"),
                        },
                    ),
                })
                .collect();
            let (value, provenance) = merge(cx, &FieldType::Text, per);
            let actions = if devices.len() == 1 {
                vec![RowAction::Edit]
            } else {
                Vec::new()
            };
            out.push(derived(DerivedRow {
                kind: "device",
                name: "position",
                label: text!("field-device-derived-position").into(),
                partner: Some((
                    "derived.position",
                    EditRoute::Command {
                        command: AttachChildren::NAME.to_owned(),
                    },
                    false,
                )),
                category: Category::Structure,
                ty: FieldType::Text,
                value,
                provenance,
                actions,
            }));
        }
        // A valve terminal's positions (a terminal drawn before as a free box shows its positions nowhere on
        // its page): each with what holds it, read-only; the window words the blanking plates and the empty ones.
        if let [one] = devices.as_slice() {
            let cells = ew_derive::terminal_cells(q, *one);
            if !cells.is_empty() {
                let text = cells
                    .iter()
                    .map(|c| {
                        let what = match &c.slot {
                            ew_derive::ValveSlot::Valve { device, .. } => device_tag_text(q, *device),
                            ew_derive::ValveSlot::Blank { .. } => "blanking plate".to_owned(),
                            ew_derive::ValveSlot::Empty => "empty".to_owned(),
                        };
                        format!("{} {what}", c.position)
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                out.push(derived(DerivedRow {
                    kind: "device",
                    name: "valve_positions",
                    label: text!("field-device-derived-valve-positions").into(),
                    partner: None,
                    category: Category::Structure,
                    ty: FieldType::Text,
                    value: RowValue::One {
                        json: Value::String(text.clone()),
                        text,
                    },
                    provenance: Provenance::Derived {
                        via: text!("via-valve-positions"),
                    },
                    actions: Vec::new(),
                }));
            }
        }
        // The variant of one device's part (doc 07 §2.5, §5): the part's own numbers, then each variant by name and
        // number; choosing one writes it into the part use (`fields.set` of `parts`, through `Session::layout_edit`).
        if let [one] = devices.as_slice()
            && let Some((_, use_, part)) = variant_use(q, *one)
        {
            let options = variant_options(q, &part.item);
            let current = variant_label(q, &part.item, use_.part.variant.as_ref().map(|v| v.as_str()));
            out.push(derived(DerivedRow {
                kind: "device",
                name: "variant",
                label: text!("field-device-derived-variant").into(),
                partner: Some((
                    "derived.variant",
                    EditRoute::Command {
                        command: SetFields::NAME.to_owned(),
                    },
                    false,
                )),
                category: Category::Identity,
                ty: FieldType::Enum { options },
                value: RowValue::One {
                    json: Value::String(current.clone()),
                    text: current,
                },
                provenance: Provenance::Authored,
                actions: vec![RowAction::Edit],
            }));
        }
        // The technical data (doc 07 §9.1 step 4), each value its own row with its word and unit, as Parts shows a
        // part's: the values the part's kind declares (`ew_derive::part_fields`), set or not, then every other the part
        // or the device holds. The device's own value wins over its part's; a text typed is the device's own, read as
        // Parts reads it, and an empty one takes it back to the part's (`fields.set` of `tech_data`, through
        // `Session::layout_edit`). The stored list has no row of its own. Over several devices, the rows every one has,
        // "varies" where they differ; a text typed is given to each in one step.
        out.extend(tech_rows(q, cx, &devices));
        // A strip's accessories its terminals' parts bring: one row per kind, the part counted, typed over to take
        // another part, emptied to leave it off the strip (the strip's choice, through `Session::layout_edit`).
        if let [one] = devices.as_slice() {
            for (name, _, part, with) in strip_accessory_rows(q, *one) {
                let with: Vec<String> = with
                    .iter()
                    .filter_map(|p| q.parts().get(*p).map(|c| c.item.part_number.as_str().to_owned()))
                    .collect();
                out.push(derived(DerivedRow {
                    kind: "device",
                    name: &name,
                    label: accessory_label(&name),
                    partner: Some((
                        &name,
                        EditRoute::Command {
                            command: SetFields::NAME.to_owned(),
                        },
                        false,
                    )),
                    category: Category::Part,
                    ty: FieldType::Optional(Box::new(FieldType::Text)),
                    value: RowValue::One {
                        json: Value::String(part.clone()),
                        text: part,
                    },
                    provenance: Provenance::Derived {
                        via: text!("via-with", with.join(", ")),
                    },
                    actions: vec![RowAction::Edit],
                }));
            }
        }
        // A cabinet's own size (doc 12 §2.8), read-only: what it was set with; where its part gives other sizes now, a
        // line under it says so, with Change its cabinet… (the part dialog of the cabinet).
        if let [one] = devices.as_slice() {
            out.extend(cabinet_row(q, *one));
        }
        // A cable's gland where it leaves its cabinet (doc 12 §3.9): its part, chosen or proposed from the cable's outer
        // diameter, typed over to choose another gland of the project and emptied to take the proposal back; and the
        // hole it is placed in, or not placed.
        // A cable that leaves no cabinet says why it needs no gland, or has none yet, under an empty Gland row.
        if let [one] = devices.as_slice()
            && cable_gland(q, *one).is_none()
            && let Some(why) = no_gland_why(q, *one)
        {
            let mut row = derived(DerivedRow {
                kind: "device",
                name: "gland",
                label: text!("field-device-derived-gland").into(),
                partner: Some((
                    "derived.gland",
                    EditRoute::Command {
                        command: SetFields::NAME.to_owned(),
                    },
                    false,
                )),
                category: Category::Part,
                ty: gland_choice(q),
                value: RowValue::One {
                    json: Value::String(String::new()),
                    text: String::new(),
                },
                provenance: Provenance::Derived { via: why.clone() },
                actions: vec![RowAction::Edit],
            });
            row.row.note = Some(why);
            out.push(row);
        }
        if let [one] = devices.as_slice()
            && let Some(g) = cable_gland(q, *one)
        {
            let (part, via) = gland_part(q, &g);
            let mut row = derived(DerivedRow {
                kind: "device",
                name: "gland",
                label: text!("field-device-derived-gland").into(),
                partner: Some((
                    "derived.gland",
                    EditRoute::Command {
                        command: SetFields::NAME.to_owned(),
                    },
                    false,
                )),
                category: Category::Part,
                ty: gland_choice(q),
                value: RowValue::One {
                    json: Value::String(part.clone()),
                    text: part,
                },
                provenance: via.map_or(Provenance::Authored, |via| Provenance::Derived { via }),
                actions: vec![RowAction::Edit],
            });
            // Without a gland part, or with one chosen that does not clamp the cable, the reason stands under the row,
            // with what to do.
            row.row.note = no_gland_why(q, *one);
            out.push(row);
            let hole = g.placed.and_then(|f| {
                let feature = q.table::<ew_schema::SurfaceFeature>().get(f)?.clone();
                let no = q
                    .get::<ew_derive::layout::SurfaceFeatures>(feature.surface)
                    .iter()
                    .find(|h| {
                        h.owners
                            .iter()
                            .any(|o| matches!(o, ew_derive::layout::Owner::ByHand { feature: x } if *x == f))
                    })?
                    .no;
                let page = ew_derive::layout::surface_page(q, feature.surface).and_then(|p| folio_of(q, p));
                Some((format!("H{no}"), page))
            });
            let (text, via) = match hole {
                Some((no, Some(page))) => (no, text!("via-gland-hole-on-page", page)),
                Some((no, None)) => (no, text!("via-gland-hole-placed")),
                None => (String::new(), text!("via-gland-hole-not-placed")),
            };
            out.push(derived(DerivedRow {
                kind: "device",
                name: "gland_hole",
                label: text!("field-device-derived-gland-hole").into(),
                partner: None,
                category: Category::Part,
                ty: FieldType::Text,
                value: RowValue::One {
                    json: Value::String(text.clone()),
                    text,
                },
                provenance: Provenance::Derived { via },
                actions: Vec::new(),
            }));
        }
        // The PLC a bus device belongs to ("no such field in the switch's properties"): a station names
        // its PLC, read-only; a bus device in no PLC (JSON null) is given to one by choosing it, the PLCs by ID
        // (`plc.add_to_plc`, which the window runs).
        if let [one] = devices.as_slice() {
            let row = |value, options, actions: Vec<RowAction>| {
                let partner = (!actions.is_empty()).then(|| {
                    let route = EditRoute::Command {
                        command: "plc.add_to_plc".to_owned(),
                    };
                    ("derived.plc", route, false)
                });
                derived(DerivedRow {
                    kind: "device",
                    name: "plc",
                    label: text!("field-device-derived-plc").into(),
                    partner,
                    category: Category::Identity,
                    ty: FieldType::Enum { options },
                    value,
                    provenance: Provenance::Derived {
                        via: text!("via-plc-station"),
                    },
                    actions,
                })
            };
            match crate::output::rack::plc_offer(q, *one) {
                crate::output::rack::PlcOffer::Station(name) => out.push(row(
                    RowValue::One {
                        json: Value::String(name.clone()),
                        text: name,
                    },
                    Vec::new(),
                    Vec::new(),
                )),
                crate::output::rack::PlcOffer::BusDevice => {
                    let options = q
                        .table::<ew_schema::PlcConfigProject>()
                        .iter()
                        .map(|(id, _)| id.as_uuid().to_string())
                        .collect();
                    out.push(row(
                        RowValue::One {
                            json: Value::Null,
                            text: "in no PLC".to_owned(),
                        },
                        options,
                        vec![RowAction::Edit],
                    ));
                }
                _ => {}
            }
        }
        // A fluid source's medium: the medium
        // its port's net carries, with where it is defined, chosen among the project's media as a tube's is.
        if let [one] = devices.as_slice()
            && let Some(row) = source_medium_row(q, cx, *one)
        {
            out.push(row);
        }
        // Any other fluid device's ports with the medium each carries and from where.
        if let [one] = devices.as_slice() {
            out.extend(fluid_port_rows(q, *one));
        }
        // A stand-alone valve's solenoids: one row each, where its coil is drawn (a link that goes there, or
        // draws it while it is not) and the PLC output that drives it.
        if let [one] = devices.as_slice() {
            for (k, s) in crate::output::rack::solenoids(q, *one).into_iter().enumerate() {
                let via = s.output.as_ref().map_or_else(
                    || text!("via-no-plc-output"),
                    |o| text!("via-plc-output", o.clone()),
                );
                // A terminal valve's solenoid says where it is driven from: an output inside the terminal,
                // or a pin of a multipin terminal's plug; the window words it.
                let seat = match &s.seat {
                    None => Value::Null,
                    Some(crate::output::rack::SolenoidSeat::Terminal { terminal, channel }) => {
                        serde_json::json!({
                        "kind": "terminal", "terminal": terminal, "output": s.output,
                        "channel": channel.map(|c| c.to_string()) })
                    }
                    Some(crate::output::rack::SolenoidSeat::Multipin {
                        terminal,
                        terminal_device,
                        pin,
                        plug,
                    }) => {
                        serde_json::json!({ "kind": "multipin", "terminal": terminal, "pin": pin, "plug": plug,
                            "terminal_device": terminal_device.to_string() })
                    }
                };
                let value = RowValue::One {
                    json: serde_json::json!({
                        "name": s.name, "function": s.function.to_string(), "drawn": s.drawn, "seat": seat }),
                    text: s.drawn.clone().unwrap_or_default(),
                };
                out.push(derived(DerivedRow {
                    kind: "device",
                    name: &format!("solenoid[{k}]"),
                    label: text!("props-solenoid", s.name.clone()).into(),
                    partner: None,
                    category: Category::Structure,
                    ty: FieldType::Link {
                        kind: "solenoid".into(),
                    },
                    value,
                    provenance: Provenance::Derived { via },
                    actions: Vec::new(),
                }));
            }
        }
        // An actuator's Driven by and its sensors, a mounted sensor's Mounted on and Input (doc 11 §3.4).
        if let [one] = devices.as_slice() {
            out.extend(super::fluid_rows::sensor_rows(q, *one));
            // Its Duty group's figures (doc 11 §5.7).
            out.extend(super::fluid_rows::duty_rows(q, *one));
        }
        // A multipin valve terminal's plug: where it is drawn (a link that goes there), or that it is not, which
        // draws it on an electrical page.
        if let [one] = devices.as_slice()
            && let Some(plug) = crate::output::rack::terminal_plug(q, *one)
        {
            let value = RowValue::One {
                json: serde_json::json!({ "terminal": one.as_uuid().to_string(), "drawn": plug.drawn }),
                text: plug.drawn.clone().unwrap_or_default(),
            };
            out.push(derived(DerivedRow {
                kind: "device",
                name: "plug",
                label: text!("field-device-derived-plug").into(),
                partner: None,
                category: Category::Structure,
                ty: FieldType::Link { kind: "plug".into() },
                value,
                provenance: Provenance::Derived {
                    via: text!("via-plug"),
                },
                actions: Vec::new(),
            }));
        }
        // The main location.
        let per: Vec<(Option<Value>, Provenance)> = devices
            .iter()
            .map(|d| {
                let loc = main_location(q, *d);
                (loc.map(Value::String), Session::main_location_provenance())
            })
            .collect();
        let (value, provenance) = merge(cx, &FieldType::Text, per);
        out.push(derived(DerivedRow {
            kind: "device",
            name: "main_location",
            label: text!("field-device-derived-main-location").into(),
            partner: None,
            category: Category::Placement,
            ty: FieldType::Text,
            value,
            provenance,
            actions: Vec::new(),
        }));
        // The connection points of the device's functions: for one device, each pin is editable in place
        // (`cp_overrides[].designation`) with its designation as text, Overridden provenance, Reset, and duplicate
        // collision notes; over several devices, read-only labels merged by position.
        if let [device] = devices.as_slice() {
            let tag = device_tag_text(q, *device);
            for (n, entry) in device_cp_entries(q, *device).into_iter().enumerate() {
                let point = serde_json::json!({
                    "label": entry.label,
                    "function": entry.function.as_uuid().to_string(),
                    "idx": entry.idx,
                    "pin": entry.pin_num,
                    "designation": entry.cp.designation,
                    "default": entry.base,
                    "overridden": entry.overridden,
                    "unused": entry.cp.unused,
                });
                let provenance = if entry.overridden {
                    Provenance::Overridden {
                        note: text!("via-cp-override", entry.base.clone()),
                    }
                } else {
                    Provenance::Derived {
                        via: text!("via-function-definition"),
                    }
                };
                let mut actions = vec![RowAction::Edit];
                if entry.overridden {
                    actions.push(RowAction::Reset);
                }
                let mut built = derived(DerivedRow {
                    kind: "device",
                    name: &format!("cp[{n}]"),
                    label: pin_label(entry.pin_num, entry.fn_kind.clone()),
                    partner: Some((
                        &format!("derived.cp[{n}]"),
                        EditRoute::Command {
                            command: SetFields::NAME.to_owned(),
                        },
                        false,
                    )),
                    category: Category::ConnectionPoints,
                    ty: FieldType::Ident,
                    value: RowValue::One {
                        json: point,
                        text: entry.cp.designation,
                    },
                    provenance,
                    actions,
                });
                built.row.note = entry
                    .duplicate
                    .map(|other| text!("props-cp-duplicate", tag.clone(), other));
                if let Some(fk) = entry.fn_kind {
                    built.row.words = vec![fk];
                }
                out.push(built);
            }
        } else {
            let per_device: Vec<Vec<(String, Value)>> = devices
                .iter()
                .map(|d| {
                    device_cp_entries(q, *d)
                        .into_iter()
                        .map(|e| {
                            let point = serde_json::json!({
                                "label": e.label,
                                "function": e.function.as_uuid().to_string(),
                                "idx": e.idx,
                                "unused": e.cp.unused,
                            });
                            (e.label, point)
                        })
                        .collect()
                })
                .collect();
            let rows = per_device.iter().map(Vec::len).max().unwrap_or(0);
            for n in 0..rows {
                let per: Vec<(Option<Value>, Provenance)> = per_device
                    .iter()
                    .map(|labels| {
                        (
                            labels.get(n).map(|(l, _)| Value::String(l.clone())),
                            Provenance::Derived {
                                via: text!("via-function-definition"),
                            },
                        )
                    })
                    .collect();
                let (value, provenance) = merge(cx, &FieldType::Text, per);
                out.push(derived(DerivedRow {
                    kind: "device",
                    name: &format!("cp[{n}]"),
                    label: pin_label(n + 1, None),
                    partner: None,
                    category: Category::ConnectionPoints,
                    ty: FieldType::Text,
                    value,
                    provenance,
                    actions: Vec::new(),
                }));
            }
        }
        out
    }
}

/// One connection point of a device in deterministic display order.
pub(crate) struct DeviceCpEntry {
    pub function: Id<ew_schema::Function>,
    pub idx: u16,
    pub pin_num: usize,
    pub cp: ew_derive::Cp,
    pub label: String,
    pub base: String,
    pub overridden: bool,
    pub duplicate: Option<crate::Text>,
    pub fn_kind: Option<crate::Text>,
}

/// The non-overridden designation of connection point `idx` on `function`.
pub(crate) fn base_cp_designation(q: &Q, function: Id<ew_schema::Function>, idx: u16) -> Option<String> {
    ew_derive::base_cp_designation(q, function, idx)
}

/// Another symbol/function place on `device` that already uses `designation`, if any.
pub(crate) fn duplicate_cp_host(
    q: &Q,
    device: Id<Device>,
    function: Id<ew_schema::Function>,
    designation: &str,
) -> Option<crate::Text> {
    if designation.is_empty() {
        return None;
    }
    for other in q.idx().functions_of_device(device) {
        if other == function {
            continue;
        }
        if let Some(cp) =
            (q.get::<ew_derive::FunctionCps>(other).iter()).find(|cp| cp.designation == designation)
        {
            // Where that pin is drawn ([`ew_derive::cp_rep`]), else what the function is.
            let place = ew_derive::cp_rep(q, other, cp.idx)
                .and_then(|r| super::rep_location(q, r))
                .map(crate::Text::bare)
                .or_else(|| {
                    q.functions()
                        .get(other)
                        .and_then(|f| crate::output::navigators::function_kind_short(q, f))
                })
                .unwrap_or_else(|| crate::Text::bare(""));
            return Some(place);
        }
    }
    None
}

/// All connection points of `device` sorted in natural label order.
pub(crate) fn device_cp_entries(q: &Q, device: Id<Device>) -> Vec<DeviceCpEntry> {
    let fns: Vec<Id<ew_schema::Function>> = q.idx().functions_of_device(device).collect();
    let multi = fns.len() > 1;
    let mut entries = Vec::new();
    for function in fns {
        let func = q.functions().get(function);
        let fn_kind = multi
            .then(|| func.and_then(|f| crate::output::navigators::function_kind_short(q, f)))
            .flatten();
        let cps = q.get::<ew_derive::FunctionCps>(function);
        for (pin_pos, cp) in cps.iter().enumerate() {
            let label = cp_label(
                q,
                ew_derive::CpRef {
                    function,
                    idx: cp.idx,
                },
            );
            let base = base_cp_designation(q, function, cp.idx).unwrap_or_else(|| cp.designation.clone());
            let overridden = func.is_some_and(|f| {
                f.cp_overrides
                    .iter()
                    .any(|o| o.idx == cp.idx && o.designation.is_some())
            });
            let duplicate = duplicate_cp_host(q, device, function, &cp.designation);
            entries.push(DeviceCpEntry {
                function,
                idx: cp.idx,
                pin_num: pin_pos + 1,
                cp: cp.clone(),
                label,
                base,
                overridden,
                duplicate,
                fn_kind: fn_kind.clone(),
            });
        }
    }
    entries.sort_by(|a, b| {
        ew_mltext::natural_cmp(&a.label, &b.label)
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| a.function.cmp(&b.function))
            .then_with(|| a.idx.cmp(&b.idx))
    });
    entries
}

/// Builds the `fields.set` command that sets or clears the designation override of CP `idx` on `function`,
/// preserving all other override fields (`unused`, `alias`, `description`, `closure`, `extra`). A name typed so is a
/// person's: it takes the program's mark with it (`by_program`), and so does Reset.
pub(crate) fn cp_designation_command(
    q: &Q,
    function: Id<ew_schema::Function>,
    idx: u16,
    text: &str,
) -> Result<crate::AnyCommand, crate::output::LayoutEditError> {
    let Some(func) = q.functions().get(function) else {
        return Err(crate::output::LayoutEditError::Refused(text!(
            "refusal-cp-missing"
        )));
    };
    if !q
        .get::<ew_derive::FunctionCps>(function)
        .iter()
        .any(|c| c.idx == idx)
    {
        return Err(crate::output::LayoutEditError::Refused(text!(
            "refusal-cp-missing"
        )));
    }
    let base = base_cp_designation(q, function, idx);
    let trimmed = text.trim();
    let clear = trimmed.is_empty() || base.as_deref() == Some(trimmed);
    let ident = if clear {
        None
    } else {
        Some(
            ew_mltext::Ident::from_input(trimmed)
                .map_err(|e| crate::output::LayoutEditError::Refused(crate::ident_error_text(&e)))?,
        )
    };
    let mut list: Vec<ew_schema::CpOverride> = func.cp_overrides.iter().cloned().collect();
    let at = list.iter().position(|o| o.idx == idx);
    match (at, ident) {
        (Some(i), Some(d)) => {
            list[i].designation = Some(d);
            list[i].by_program = false;
        }
        (None, Some(d)) => {
            list.push(ew_schema::CpOverride {
                idx,
                designation: Some(d),
                alias: None,
                description: None,
                unused: false,
                closure: None,
                by_program: false,
                extra: Default::default(),
            });
            list.sort_by_key(|o| o.idx);
        }
        (Some(i), None) => {
            list[i].designation = None;
            list[i].by_program = false;
            let o = &list[i];
            if o.alias.is_none()
                && o.description.is_none()
                && !o.unused
                && o.closure.is_none()
                && o.extra.is_empty()
            {
                list.remove(i);
            }
        }
        (None, None) => {}
    }
    let value = if list.is_empty() {
        Value::Null
    } else {
        serde_json::to_value(&list).unwrap_or(Value::Null)
    };
    crate::AnyCommand::of(&SetFields {
        kind: KindName::Function,
        targets: vec![function.cast()],
        path: "cp_overrides".to_owned(),
        value,
        copies: Vec::new(),
    })
    .map_err(crate::output::LayoutEditError::Command)
}

/// The Bus symbol rows' Drawn with of a device's bus symbol selected on a page (doc 10 §2.7): with what a bus page
/// draws the device, the program's symbol from its part's network ports or the part's own, the note on how it follows
/// the part, and the way to another look (Make my own from it…, which opens Parts at the part's card "On a bus page";
/// with his own, the drawing); `None` for a device without a part with network ports.
pub(super) fn bus_symbol_row(q: &Q, device: Id<Device>) -> Option<Built> {
    let parts = q.parts();
    let (copy, part) = q.devices().get(device)?.parts.iter().find_map(|u| {
        let c = parts.get(u.part.copy)?;
        ew_derive::has_bus_ports(&c.item).then(|| (u.part.copy, c.item.clone()))
    })?;
    let number = part.part_number.to_string();
    let own = ew_derive::own_bus_symbol(q, &part).map(|s| ew_derive::text_in(&s.item.name, None).to_owned());
    // The value is worded by the program ("the program's", "your own"), so it follows the window's language.
    let (word, note, link) = match (&own, &part.bus_symbol) {
        (Some(name), Some(r)) => (
            text!("bus-symbol-own"),
            text!("bus-symbol-own-note", name.clone()),
            super::RowLink {
                label: text!("bus-symbol-open"),
                actions: vec![(
                    "parts.open",
                    serde_json::json!({"symbol": format!("library:{}:{}", r.library.as_uuid(), r.item.as_uuid())}),
                )],
            },
        ),
        _ => (
            text!("bus-symbol-program"),
            text!("bus-symbol-derived-note", number.clone()),
            super::RowLink {
                label: text!("bus-symbol-make-own"),
                actions: vec![(
                    "parts.open",
                    serde_json::json!({"part": format!("id:{}", copy.as_uuid()), "field": "bus_symbol"}),
                )],
            },
        ),
    };
    let mut row = derived(DerivedRow {
        kind: "representation",
        name: "bus_symbol",
        label: text!("field-representation-derived-bus-symbol").into(),
        partner: None,
        category: Category::BusSymbol,
        ty: FieldType::Text,
        value: RowValue::One {
            json: serde_json::json!({"part": number, "own": own}),
            text: word.english(),
        },
        provenance: Provenance::Derived {
            via: text!("via-part"),
        },
        actions: Vec::new(),
    });
    row.row.note = Some(note);
    row.row.link = Some(link);
    row.row.words = vec![word];
    Some(row)
}

/// The Cabinet row of an enclosure's device (doc 12 §2.8, doc 16 §6.1): the cabinet's own size, read-only, as it was
/// set ([`crate::output::enclosure_part::cabinet_size`]); where its part's enclosure section (but the plate) differs now,
/// the line under it that says so and its Change its cabinet…, the part dialog of the cabinet. `None` for a device that
/// is no enclosure's.
fn cabinet_row(q: &Q, device: Id<Device>) -> Option<Built> {
    let (_, enclosure) = (q.table::<ew_schema::Enclosure>().iter()).find(|(_, e)| e.device == device)?;
    let own = enclosure.section.clone();
    let size = crate::output::enclosure_part::cabinet_size(q, own.as_ref());
    let mut row = derived(DerivedRow {
        kind: "device",
        name: "cabinet",
        label: text!("field-device-derived-cabinet").into(),
        partner: None,
        category: Category::Part,
        ty: FieldType::Text,
        value: RowValue::One {
            json: Value::String(size.english()),
            text: size.english(),
        },
        provenance: Provenance::Derived {
            via: text!("via-cabinet-set"),
        },
        actions: Vec::new(),
    });
    if crate::output::enclosure_part::cabinet_apart(q, device) {
        row.row.note = Some(text!("cabinet-part-differs"));
        row.row.link = Some(super::RowLink {
            label: text!("cabinet-change"),
            actions: vec![
                (
                    "select.set",
                    serde_json::json!({ "ids": [device.as_uuid().to_string()] }),
                ),
                ("part.choose", serde_json::json!({})),
            ],
        });
    }
    row.row.words = vec![size];
    Some(row)
}
