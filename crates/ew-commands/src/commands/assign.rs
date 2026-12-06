// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `part.assign` (`AssignPart`, FR-PRT-023): the one part assignment command.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_mltext::Ident;

use ew_schema::{
    ContactKind, Device, Extra, FnDef, FnRole, Function, FunctionKind, Kind, LibCopy, Part, PartRef, PartUse,
};
use ew_units::Dec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::library::check_copy;
use crate::error::CmdError;
use crate::meta::{CommandMeta, Cost};
use crate::proxy::{Dec3S, IdentS, UuidS};
use crate::tx::TxBuilder;

/// From this many devices on, `part.assign` is `Bulk` (interactive below 50 devices).
pub const ASSIGN_BULK_FROM: usize = 50;

/// How `part.assign` changes a device's part uses (FR-PRT-023).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssignModeParam {
    /// Adds a part use after the device's existing ones (the default).
    #[default]
    Append,
    /// Replaces every part use of the device by the one part use.
    ReplaceAll,
    /// Replaces each part use of the copy `from` by the part (a device that does not use `from` is refused).
    Replace,
}

/// What a placed device on a rail does when its part changes (`part.assign`'s `on_rail`, doc 12 §3.5).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OnRail {
    /// It stays and a wider part pushes the items after it (the default).
    #[default]
    Push,
    /// Its placements on a rail are removed; nothing else moves.
    Unplace,
}

fn is_push(o: &OnRail) -> bool {
    *o == OnRail::Push
}

/// `part.assign` (`AssignPart`): assigns a part to devices in one undo step, embedding the
/// library copies it needs (the command carries the documents, never reads a library).
///
/// Each document of `copies` (the `lib/` JSON form, the part's closure as the caller resolved it) is checked as
/// `library.embed` checks it, at `/copies/i`; a copy the project holds with the same hash is reused (not inserted
/// again), one it holds with another hash (another version of the item) is refused: "update from library first"
/// (`library.update`, FR-PRT-014). The others are inserted. Then each device's part uses change by `mode`:
/// - `append` (the default): a part use `{part, qty}` is added after the existing ones;
/// - `replace_all`: the part uses become the one `{part, qty}`;
/// - `replace`: every part use of the copy `from` becomes `{part, qty}` (without `qty`: the replaced use's
///   quantity); the variant is dropped. A device without a part use of `from` is refused.
///
/// A placement of a device whose part copy leaves the device follows the one copy the change adds, and a placement on
/// a rail keeps its edge towards the rail's start, a wider part pushing the items after it: the normaliser
/// `part_placements`, which every change of a device's parts passes (FR-LAY-007, doc 12 §3.5). With `on_rail`
/// `unplace`, the devices' placements on a rail are removed instead and nothing else moves; a part the rail does not
/// take is unplaced whatever `on_rail` says. A placed strip whose terminal the change widened pushes the items after
/// it on its rail, as a growing strip does, in every mode.
///
/// `variant` names a variant the part holds (doc 07 §3.3 rule 7): the new part uses reference it. Replacing a part drops
/// the accessory choices that the parts left on the device no longer name (rule 8, the normaliser `stale_choices`, which
/// every way of changing a device's parts passes).
///
/// `qty` defaults to 1. A device whose part is replaced by one drawn otherwise is drawn as its new part draws it, its
/// functions following the new part's entries and its wires the pins of the same name (the normaliser
/// `part_functions`, doc 07 §5.11); a replacement by a part of the same definition that lacks a pin something is on is
/// refused, as it would leave it on no pin. Rejected, with the pointer: an empty device list (`/devices`), a device listed twice or that does
/// not exist (`/devices/i`), `part` neither held nor in `copies` (`/part`), a copy listed twice or held at another
/// version (`/copies/i`), `replace` without `from` and `from` with another mode (`/from`), a device that does not
/// use `from` (`/devices/i`), `qty` ≤ 0 (`/qty`), a variant the part does not hold (`/variant`). Cost: `Interactive` below 50 devices, `Bulk` from 50
/// ([`ASSIGN_BULK_FROM`]). Outcome: the first device.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignPart {
    /// The devices, at least one.
    #[schemars(with = "Vec<UuidS>")]
    pub devices: Vec<Id<Device>>,
    /// The part's copy ID, `v5(NS_LIBCOPY, library ‖ item)`: held by the project or in `copies`.
    #[schemars(with = "UuidS")]
    pub part: Id<Part>,
    /// The library documents to embed (`lib/` JSON form): the part and its closure; may be empty when the
    /// project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// How the part uses change; default `append`.
    #[serde(default, skip_serializing_if = "is_append")]
    pub mode: AssignModeParam,
    /// The copy ID of the part to replace; with mode `replace` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub from: Option<Id<Part>>,
    /// The quantity in the part's order unit; default 1 (`replace`: the replaced use's quantity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Dec3S>")]
    pub qty: Option<Dec3>,
    /// A variant key of the part (`BU`); absent: the part's own numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub variant: Option<Ident>,
    /// What a device placed on a rail does: `push` (the default) or `unplace`.
    #[serde(default, skip_serializing_if = "is_push")]
    pub on_rail: OnRail,
    /// When `mode` is `append`, also instantiate the appended part's `function_template` entries as unplaced
    /// `FnRole::Aux` functions attributed to the appended `PartUse` (without touching `parts[0]` or `Main`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub instantiate_aux: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// `part.attach_aux` (`AttachAuxPart`): appends an auxiliary part to a device (with `qty` and optional `variant`)
/// and instantiates its `function_template` entries as unplaced `FnRole::Aux` functions without ever replacing
/// `parts[0]` or the parent's `Main` function.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AttachAuxPart {
    /// The parent device.
    #[schemars(with = "UuidS")]
    pub device: Id<Device>,
    /// The auxiliary part's copy ID, `v5(NS_LIBCOPY, library ‖ item)`: held by the project or in `copies`.
    #[schemars(with = "UuidS")]
    pub part: Id<Part>,
    /// The library documents to embed (`lib/` JSON form): the part and its closure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// The quantity in the part's order unit; default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Dec3S>")]
    pub qty: Option<Dec3>,
    /// A variant key of the part; absent: the part's own numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub variant: Option<Ident>,
}

impl Command for AttachAuxPart {
    const NAME: &'static str = "part.attach_aux";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        AssignPart {
            devices: vec![self.device],
            part: self.part,
            copies: self.copies.clone(),
            mode: AssignModeParam::Append,
            from: None,
            qty: self.qty,
            variant: self.variant.clone(),
            on_rail: OnRail::Push,
            instantiate_aux: true,
        }
        .run(tx)
    }
}

/// Instantiates every `function_template` entry of `part_id` onto `device` as an unplaced `FnRole::Aux` function
/// attributed to `PartUse` index `use_idx`.
fn instantiate_aux_functions(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    part_id: Id<Part>,
    use_idx: Option<u16>,
) -> Result<(), CmdError> {
    let part = tx.require::<LibCopy<Part>>(part_id)?;
    let entries = part.item.function_template.clone();
    for (i, entry) in entries.iter().enumerate() {
        let def: Id<FnDef> =
            ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
        let kind = if tx
            .get::<LibCopy<FnDef>>(def)
            .is_some_and(|d| d.item.contact_kind == ContactKind::BlackBox)
        {
            FunctionKind::BlackBox
        } else {
            FunctionKind::Normal
        };
        let f_id: Id<Function> = tx.mint();
        tx.insert(Function {
            id: f_id,
            v: 1,
            device: Some(device),
            def,
            role: FnRole::Aux,
            kind,
            cp_overrides: Default::default(),
            source_ref: None,
            template_entry: u16::try_from(i).ok(),
            part_use: use_idx,
            bus_port: None,
            extra: Extra::new(),
        })?;
    }
    Ok(())
}

pub(super) fn is_append(m: &AssignModeParam) -> bool {
    *m == AssignModeParam::Append
}

/// Embeds the documents of a command's `copies` parameter (`/copies/i`): each is checked as `library.embed` checks
/// it; one the project holds with the same hash is skipped, one it holds with another hash refused ("update from
/// library first"). Returns the copy keys the transaction holds afterwards (inserted or reused).
pub(crate) fn embed_closure(
    command: &'static str,
    tx: &mut TxBuilder<'_>,
    copies: &[Value],
) -> Result<BTreeSet<ew_model::AnyKey>, CmdError> {
    let project = tx.project().id.as_uuid();
    let mut seen = BTreeSet::new();
    let mut new = Vec::new();
    for (i, value) in copies.iter().enumerate() {
        let at = format!("/copies/{i}");
        let (doc, l) = check_copy(command, &at, value, project)?;
        let kind = doc.kind().expect("an implemented kind");
        let key = (kind, l.id);
        if !seen.insert(key) {
            return Err(CmdError::invalid_params(
                command,
                at,
                text!("refusal-params-copy-twice"),
            ));
        }
        if let Some(held) = tx.row(&key).and_then(|r| r.to_document()) {
            let Some(meta) = held.copy_meta() else {
                unreachable!("a held copy is of an implemented kind")
            };
            if meta.sha256 != l.claimed {
                return Err(CmdError::invalid_params(
                    command,
                    at,
                    text!(
                        "refusal-assign-held-other-hash",
                        crate::words::document_item(tx, &held),
                        meta.version.to_string()
                    ),
                ));
            }
            continue;
        }
        new.push(doc);
    }
    for doc in new {
        let Ok(row) = ew_model::AnyRow::from_document(doc) else {
            unreachable!("check_copy refuses an unknown kind")
        };
        tx.insert_row(row)?;
    }
    Ok(seen)
}

impl Command for AssignPart {
    const NAME: &'static str = "part.assign";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn cost(&self, _model: &ew_model::Model) -> Cost {
        if self.devices.len() >= ASSIGN_BULK_FROM {
            Cost::Bulk
        } else {
            Cost::Interactive
        }
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let name = Self::NAME;
        if self.devices.is_empty() {
            return Err(CmdError::invalid_params(
                name,
                "/devices",
                text!("refusal-params-no-device"),
            ));
        }
        let mut listed = BTreeSet::new();
        for (i, d) in self.devices.iter().enumerate() {
            if !listed.insert(*d) {
                return Err(CmdError::invalid_params(
                    name,
                    format!("/devices/{i}"),
                    text!("refusal-params-device-twice"),
                ));
            }
            if !tx.exists::<Device>(*d) {
                return Err(CmdError::invalid_params(
                    name,
                    format!("/devices/{i}"),
                    text!("refusal-params-device-gone"),
                ));
            }
        }
        if let Some(qty) = self.qty {
            if qty <= Dec3::ZERO {
                return Err(CmdError::invalid_params(
                    name,
                    "/qty",
                    text!("refusal-assign-quantity"),
                ));
            }
        }
        match (self.mode, self.from) {
            (AssignModeParam::Replace, None) => {
                return Err(CmdError::invalid_params(
                    name,
                    "/from",
                    text!("refusal-assign-replace-needs-from"),
                ));
            }
            (AssignModeParam::Append | AssignModeParam::ReplaceAll, Some(_)) => {
                return Err(CmdError::invalid_params(
                    name,
                    "/from",
                    text!("refusal-assign-from-without-replace"),
                ));
            }
            _ => {}
        }
        if self.instantiate_aux && self.mode != AssignModeParam::Append {
            return Err(CmdError::invalid_params(
                name,
                "/mode",
                text!("refusal-assign-instantiate-aux-mode"),
            ));
        }
        if let Some(from) = self.from {
            for (i, d) in self.devices.iter().enumerate() {
                let dev = tx.require::<Device>(*d)?;
                if !dev.parts.iter().any(|u| u.part.copy == from) {
                    return Err(CmdError::invalid_params(
                        name,
                        format!("/devices/{i}"),
                        text!("refusal-assign-part-unused", crate::words::device(tx, *d)),
                    ));
                }
            }
        }
        embed_closure(name, tx, &self.copies)?;
        if !tx.exists::<LibCopy<Part>>(self.part) {
            return Err(CmdError::invalid_params(
                name,
                "/part",
                text!("refusal-assign-part-missing", self.part.to_string()),
            ));
        }
        if let Some(key) = &self.variant {
            let copy = tx.require::<LibCopy<Part>>(self.part)?;
            if copy.item.variant(key.as_str()).is_none() {
                return Err(CmdError::invalid_params(
                    name,
                    "/variant",
                    text!(
                        "refusal-assign-variant",
                        copy.item.part_number.as_str(),
                        key.as_str()
                    ),
                ));
            }
        }
        let qty = self.qty.unwrap_or(Dec3::ONE);
        let new_use = |qty: Dec3| PartUse {
            part: PartRef {
                variant: self.variant.clone(),
                ..PartRef::new(self.part)
            },
            qty,
            extra: ew_schema::Extra::new(),
        };
        for d in &self.devices {
            match self.mode {
                AssignModeParam::Append => {
                    let use_idx = tx
                        .get::<Device>(*d)
                        .and_then(|dev| u16::try_from(dev.parts.len()).ok());
                    tx.update::<Device>(*d, |dev| dev.parts.push(new_use(qty)))?;
                    if self.instantiate_aux {
                        instantiate_aux_functions(tx, *d, self.part, use_idx)?;
                    }
                }
                AssignModeParam::ReplaceAll => {
                    tx.update::<Device>(*d, |dev| dev.parts = vec![new_use(qty)])?
                }
                AssignModeParam::Replace => {
                    let from = self.from.expect("checked above");
                    tx.update::<Device>(*d, |dev| {
                        for u in &mut dev.parts {
                            if u.part.copy == from {
                                *u = new_use(self.qty.unwrap_or(u.qty));
                            }
                        }
                    })?;
                }
            }
            // A cable takes its cores from a cable part.
            crate::commands::terminal::cores_from_part(tx, *d, self.part)?;
            if self.on_rail == OnRail::Unplace {
                for p in tx.placements_of_device(*d) {
                    let on_rail = tx
                        .get::<ew_schema::Placement>(p)
                        .and_then(|row| match row.carrier {
                            ew_schema::CarrierRef::Carrier(c) => tx.get::<ew_schema::Carrier>(c),
                            _ => None,
                        })
                        .is_some_and(|c| c.kind == ew_schema::CarrierKind::Rail);
                    if on_rail {
                        tx.delete((Kind::Placement, p.cast()))?;
                    }
                }
            }
        }
        // A strip whose terminal the change widened pushes as a growing strip does.
        let strips: BTreeSet<Id<Device>> = self
            .devices
            .iter()
            .filter_map(|d| tx.get::<Device>(*d)?.aspects.terminal.as_ref().map(|t| t.strip))
            .collect();
        for strip in &strips {
            crate::commands::layout::push_after_growth(tx, *strip)?;
        }
        // A device's bus symbol drawn by another part: its bus lines follow its sockets, and a line at a socket the new
        // part has not is said.
        let lost = crate::commands::box_follow::follow_bus_symbols_of(tx, &self.devices)?.lost;
        let mut outcome = Outcome::primary((Kind::Device, self.devices[0].cast()));
        if !lost.is_empty() {
            let ends: Vec<ew_l10n::TextArg> = lost
                .iter()
                .map(|(f, idx)| crate::words::cp(tx, *f, *idx).into())
                .collect();
            outcome.notices.push(text!(
                "notice-assign-bus-socket-gone",
                crate::words::comma_list(ends)
            ));
        }
        outcome.notices.extend(restyled_wires(tx, true)?);
        Ok(outcome)
    }
}

/// How many wires a notice of [`restyled_wires`] names; the rest are counted.
const NAMED_WIRES: usize = 6;

/// The wires whose derived size or colour the transaction changed, one notice per change ("With the new part, 2.5 mm²
/// DBU becomes 1 mm² DBU on wires 102.1, 102.2 and 102.3"), in the order of the change's words. A part's rating sizes
/// the wires it protects and its pins' roles type their potentials (doc 08 §4.2), so a part change restyles wires it
/// does not touch, and the lists' wire rows and ferrules with them: said where the part changes (`part.assign`, a
/// device's parts set in Properties, `part.edit_copy`, `library.update`) with `by_part`, and where a device's own
/// technical value changes (its Rated current typed in Properties) without. A wire is named by its wire number.
pub(crate) fn restyled_wires(tx: &mut TxBuilder<'_>, by_part: bool) -> Result<Vec<ew_l10n::Text>, CmdError> {
    use std::collections::BTreeMap;
    let looks = |q: &ew_derive::Q| -> BTreeMap<Id<ew_schema::Connection>, String> {
        let mut out = BTreeMap::new();
        for c in q.connections().ids() {
            for (wire, props) in q.get::<ew_derive::ConnWireProps>(c).iter() {
                out.entry(*wire).or_insert_with(|| {
                    let csa = props
                        .csa
                        .as_ref()
                        .and_then(|c| ew_derive::text::csa_with_unit(&c.value));
                    let colour = props
                        .colour
                        .as_ref()
                        .map(|c| ew_derive::text::colour_text(&c.value));
                    [csa, colour].into_iter().flatten().collect::<Vec<_>>().join(" ")
                });
            }
        }
        out
    };
    let base = ew_derive::Q::new(tx.base_model());
    let before = looks(&base);
    let after = looks(&ew_derive::Q::new(tx.planning_model()?));
    let numbers = base.get::<ew_derive::WireNumbers>(());
    let mut changes: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (wire, was) in &before {
        match after.get(wire) {
            Some(now) if now != was && !was.is_empty() && !now.is_empty() => {
                if let Some(n) = numbers.number(*wire) {
                    changes
                        .entry((was.clone(), now.clone()))
                        .or_default()
                        .push(n.label.clone());
                }
            }
            _ => {}
        }
    }
    Ok(changes
        .into_iter()
        .map(|((was, now), mut wires)| {
            wires.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
            let more = wires.len().saturating_sub(NAMED_WIRES);
            let mut named: Vec<ew_l10n::TextArg> = wires
                .into_iter()
                .take(NAMED_WIRES)
                .map(ew_l10n::TextArg::Plain)
                .collect();
            if more > 0 {
                named.push(text!("notice-part-wires-more", more.to_string()).into());
            }
            let wires = crate::words::and_list(named);
            if by_part {
                text!("notice-part-wires", wires, was, now)
            } else {
                text!("notice-rating-wires", wires, was, now)
            }
        })
        .collect())
}
