// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `part.assign` (`AssignPart`, FR-PRT-023): the one part assignment command.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_mltext::Ident;

use ew_schema::{Device, Kind, LibCopy, Part, PartRef, PartUse};
use ew_units::Dec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::added_part;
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
    /// Adds the part to the device as an added part with its functions (Add part…, the default).
    #[default]
    Append,
    /// Replaces every part use of the device by the one part use, the device's own.
    ReplaceAll,
    /// Replaces one part use of the device, named whole (doc 12 §2.3): with `from`, the use of the copy `from` with the
    /// added-part number `added` (without `added`, the device's own use of `from`, the one without a number), which
    /// keeps its number (a device without that use is refused); without `from`, the device's own part (Choose part…):
    /// its own part use replaced in its place, or one given to a device without one, its added parts kept.
    Replace,
    /// Replaces every part use of the copy `from` on each device, each keeping its added-part number: the part replaced
    /// wherever it is used (Replace in this project…, a placeholder replaced on every device that has it).
    ReplaceEverywhere,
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

/// An added part taken off its device in the step that replaces the device's own part (`part.assign`'s `take_off`,
/// doc 07 §5.11): the device and the added-part number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeOff {
    /// The device, one of the command's `devices`.
    #[schemars(with = "UuidS")]
    pub device: Id<Device>,
    /// The number of the added part (`PartUse.added`).
    pub added: u16,
}

/// `part.assign` (`AssignPart`): assigns a part to devices in one undo step, embedding the
/// library copies it needs (the command carries the documents, never reads a library).
///
/// Each document of `copies` (the `lib/` JSON form, the part's closure as the caller resolved it) is checked as
/// `library.embed` checks it, at `/copies/i`; a copy the project holds with the same hash is reused (not inserted
/// again), one it holds with another hash (another version of the item) is refused: "update from library first"
/// (`library.update`, FR-PRT-014). The others are inserted. Then each device's part uses change by `mode`:
/// - `append` (the default, Add part…, doc 07 §5.11): the part is added to the device as an added part: a part use
///   `{part, qty, added: n}` after the existing ones, `n` the lowest number the device's uses do not carry, and every
///   entry of the part's function template as an unplaced auxiliary function carrying `n` (none for a part without a
///   template, a handle). The device's main function, own part and tag do not change. Where a pin name of the new
///   functions is printed on the device already, the new pins are named in the same step (13-14 becomes 23-24, 1 and
///   2 become 1.1 and 1.2), which a notice says. A device without a main function (made without a symbol) makes no
///   function: one without a part of its own takes the part as its own, a use without a number; one with a part of
///   its own takes it as an added part (doc 12 §2.3);
/// - `replace_all`: the part uses become the one `{part, qty}`, the device's own part; the functions of the added parts
///   that leave go with them where neither drawn nor wired (else the step is refused);
/// - `replace`: one part use, named whole by its part and its number (doc 12 §2.3): the use of the copy `from` with
///   the added-part number `added` (without `added`, the device's own use of `from`, the one without a number)
///   becomes `{part, qty}` (without `qty`: the replaced use's quantity), keeping its number and its variant (below).
///   The device's other uses of `from` stay. A device without that use is refused. Without `from` it is the device's
///   own part (Choose part…, doc 07 §5.11): its own part use (`Device::own_part`) becomes `{part, qty}` in its place,
///   and a device without one takes the part as its own, a use without a number; its added parts stay, and its
///   functions without an added-part number follow the new part (the normaliser `part_functions`);
/// - `replace_everywhere`: every part use of the copy `from` becomes `{part, qty}`, each keeping its number: the part
///   replaced wherever the devices use it (Replace in this project…, a placeholder replaced on every device that has
///   it). A device without a part use of `from` is refused.
///
/// An added part stays on its device unless `take_off` names it (`replace` and `replace_everywhere`, doc 07 §5.11):
/// each `{device, added}` listed is taken off in the same step, its functions that are neither drawn nor wired going
/// with it and its placements too, as Remove part takes it off (the normalisers `part_functions` and
/// `part_placements`). The whole step is refused, in words, where one listed has a function drawn or something on a
/// pin ("AUX-11's pins 23-24 are drawn at 104-C3. Delete that symbol first, or leave AUX-11 on -400K1"), and with the
/// pointer `/take_off/i` where the device is not among `devices`, has no added part of that number, or the number is
/// the use the step replaces; `take_off` with another mode is refused at `/take_off`.
///
/// A replacement never gives a device two part uses without a number of one copy (EW-INV-027): a use without a number
/// replaced by a part the device holds as its own already is refused in words; a use with a number may take that part
/// (`[P, P#1]`).
///
/// A placement of a device whose part copy leaves the device follows the one copy the change adds, and a placement on
/// a rail keeps its edge towards the rail's start, a wider part pushing the items after it: the normaliser
/// `part_placements`, which every change of a device's parts passes (FR-LAY-007, doc 12 §3.5). With `on_rail`
/// `unplace`, the devices' placements on a rail are removed instead and nothing else moves; a part the rail does not
/// take is unplaced whatever `on_rail` says. A placed strip whose terminal the change widened pushes the items after
/// it on its rail, as a growing strip does, in every mode.
///
/// `variant` names a variant the part holds (doc 07 §3.3 rule 7): the new part uses reference it. Without it a use
/// replaced by another part keeps its variant where that part holds one of the same key (the blue terminal stays blue on
/// a person's own copy of its part); where it holds none, a notice names the uses that lost theirs. Replacing a part drops
/// the accessory choices that the parts left on the device no longer name (rule 8, the normaliser `stale_choices`, which
/// every way of changing a device's parts passes).
///
/// `qty` defaults to 1. A device whose part is replaced by one drawn otherwise is drawn as its new part draws it, its
/// functions following the new part's entries and its wires the pins of the same name (the normaliser
/// `part_functions`, doc 07 §5.11); a replacement by a part of the same definition that lacks a pin something is on is
/// refused, as it would leave it on no pin. Rejected, with the pointer: an empty device list (`/devices`), a device listed twice or that does
/// not exist (`/devices/i`), `part` neither held nor in `copies` (`/part`), a copy listed twice or held at another
/// version (`/copies/i`), `from` with another mode than `replace` and `replace_everywhere`, mode
/// `replace_everywhere` without it (`/from`), `added` without `from` or with another mode than `replace` (`/added`),
/// a device that does not have the use named (`/devices/i`), a device left with two uses without a number of one copy
/// (`/devices/i`), `qty` ≤ 0 (`/qty`), a variant the part does not hold (`/variant`). Cost: `Interactive` below 50 devices, `Bulk` from 50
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
    /// The copy ID of the part to replace; with mode `replace` (without it: the device's own part) and
    /// `replace_everywhere`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub from: Option<Id<Part>>,
    /// With mode `replace` and `from`: the added-part number of the use of `from` to replace; absent: the device's own
    /// use of `from`, the one without a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u16>,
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
    /// With mode `replace` and `replace_everywhere`: the added parts taken off their devices in the same step; empty
    /// (the default): every added part stays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub take_off: Vec<TakeOff>,
}

pub(super) fn is_append(m: &AssignModeParam) -> bool {
    *m == AssignModeParam::Append
}

impl AssignPart {
    /// Refuses a `take_off` the step cannot do (`/take_off`, `/take_off/i`): another mode than `replace` and
    /// `replace_everywhere`, a device not among `devices`, a number the device's uses do not carry, the use the step
    /// replaces (`named`, of `from`), and an added part held by a drawn function or by something on a pin.
    fn check_take_off(&self, tx: &TxBuilder<'_>, named: &dyn Fn(&PartUse) -> bool) -> Result<(), CmdError> {
        let name = Self::NAME;
        if self.take_off.is_empty() {
            return Ok(());
        }
        if !matches!(
            self.mode,
            AssignModeParam::Replace | AssignModeParam::ReplaceEverywhere
        ) {
            return Err(CmdError::invalid_params(
                name,
                "/take_off",
                text!("refusal-assign-take-off-mode"),
            ));
        }
        for (i, t) in self.take_off.iter().enumerate() {
            let at = format!("/take_off/{i}");
            if !self.devices.contains(&t.device) {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!("refusal-assign-take-off-device"),
                ));
            }
            let device = crate::words::device(tx, t.device);
            let dev = tx.require::<Device>(t.device)?;
            let Some(used) = dev.parts.iter().find(|u| u.added == Some(t.added)) else {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!("refusal-assign-take-off-none", device, t.added.to_string()),
                ));
            };
            if self
                .from
                .is_some_and(|from| used.part.copy == from && named(used))
            {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!("refusal-assign-take-off-replaced", device, t.added.to_string()),
                ));
            }
            if let Some(hold) = added_part::hold(tx, t.device, t.added) {
                let part = crate::words::part_use(tx, &used.part);
                let pins = hold.pins;
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    match (hold.by, hold.one) {
                        (added_part::HeldBy::Drawn(place), true) => {
                            text!("refusal-assign-take-off-drawn-one", part, pins, place, device)
                        }
                        (added_part::HeldBy::Drawn(place), false) => {
                            text!("refusal-assign-take-off-drawn-many", part, pins, place, device)
                        }
                        (added_part::HeldBy::Wired(what), true) => {
                            text!("refusal-assign-take-off-wired-one", part, pins, what, device)
                        }
                        (added_part::HeldBy::Wired(what), false) => {
                            text!("refusal-assign-take-off-wired-many", part, pins, what, device)
                        }
                    },
                ));
            }
        }
        Ok(())
    }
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
        let everywhere = self.mode == AssignModeParam::ReplaceEverywhere;
        if self.from.is_some() && self.mode != AssignModeParam::Replace && !everywhere {
            return Err(CmdError::invalid_params(
                name,
                "/from",
                text!("refusal-assign-from-without-replace"),
            ));
        }
        if everywhere && self.from.is_none() {
            return Err(CmdError::invalid_params(
                name,
                "/from",
                text!("refusal-assign-everywhere-without-from"),
            ));
        }
        if self.added.is_some() && (self.mode != AssignModeParam::Replace || self.from.is_none()) {
            return Err(CmdError::invalid_params(
                name,
                "/added",
                text!("refusal-assign-added-without-from"),
            ));
        }
        // The use named (doc 12 §2.3): the use of `from` with the number `added`, the device's own without one; every
        // use of `from` for `replace_everywhere`.
        let named = |u: &PartUse| everywhere || u.added == self.added;
        if let Some(from) = self.from {
            for (i, d) in self.devices.iter().enumerate() {
                let dev = tx.require::<Device>(*d)?;
                let refusal = if !dev.parts.iter().any(|u| u.part.copy == from) {
                    text!("refusal-assign-part-unused", crate::words::device(tx, *d))
                } else if dev.parts.iter().any(|u| u.part.copy == from && named(u)) {
                    continue;
                } else if let Some(n) = self.added {
                    text!(
                        "refusal-assign-added-unused",
                        crate::words::device(tx, *d),
                        n.to_string()
                    )
                } else {
                    let numbers: Vec<ew_l10n::TextArg> = (dev.parts.iter())
                        .filter(|u| u.part.copy == from)
                        .filter_map(|u| u.added.map(|n| n.to_string().into()))
                        .collect();
                    text!(
                        "refusal-assign-own-unused",
                        crate::words::device(tx, *d),
                        crate::words::and_list(numbers)
                    )
                };
                return Err(CmdError::invalid_params(name, format!("/devices/{i}"), refusal));
            }
        }
        self.check_take_off(tx, &named)?;
        embed_closure(name, tx, &self.copies)?;
        if !tx.exists::<LibCopy<Part>>(self.part) {
            return Err(CmdError::invalid_params(
                name,
                "/part",
                text!("refusal-assign-part-missing", self.part.to_string()),
            ));
        }
        // A mounted cylinder sensor's own part is replaced only by a mountable one (doc 11 §3.4 rule 2).
        let own_replaced = self.mode != AssignModeParam::Append && self.added.is_none();
        // A valve on a valve terminal's position takes no part the position would not (doc 11 §3.2).
        let seated = self.devices.iter().any(|d| {
            (tx.get::<Device>(*d)
                .filter(|d| d.position.is_some())
                .and_then(|d| d.parent))
            .is_some_and(|p| crate::commands::assembly::terminal_of(tx, p).is_some())
        });
        if own_replaced
            && seated
            && let Some(copy) = tx.get::<LibCopy<Part>>(self.part)
            && copy.item.sections.plc.is_none()
        {
            crate::commands::assembly::refuse_on_position(tx, &copy)?;
        }
        if own_replaced
            && self
                .devices
                .iter()
                .any(|d| crate::commands::sensor::is_mounted(tx, *d))
        {
            crate::commands::sensor::check_mountable(tx, self.part)?;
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
        let part_ref = PartRef {
            variant: self.variant.clone(),
            ..PartRef::new(self.part)
        };
        let new_use = |qty: Dec3, added: Option<u16>| PartUse {
            part: part_ref.clone(),
            qty,
            added,
            extra: ew_schema::Extra::new(),
        };
        // The variant a use keeps on the new part, and the uses of a variant the new part has not, by its key.
        let holds: BTreeSet<String> = (tx.require::<LibCopy<Part>>(self.part)?.item.variants.iter())
            .map(|v| v.key.as_str().to_owned())
            .collect();
        let mut variants_lost: std::collections::BTreeMap<String, Vec<Id<Device>>> =
            std::collections::BTreeMap::new();
        let mut replaced = |d: Id<Device>, u: &PartUse| {
            let mut new = new_use(self.qty.unwrap_or(u.qty), u.added);
            if self.variant.is_none()
                && u.part.copy != self.part
                && let Some(v) = &u.part.variant
            {
                if holds.contains(v.as_str()) {
                    new.part.variant = Some(v.clone());
                } else {
                    variants_lost.entry(v.as_str().to_owned()).or_default().push(d);
                }
            }
            new
        };
        let mut notices = Vec::new();
        for d in &self.devices {
            let own_before = tx.require::<Device>(*d)?.own_part().map(|u| u.part.copy);
            match self.mode {
                // A device without a main function (made without a symbol) and without a part of its own takes the
                // part as its own; one with a part of its own takes it as an added part, with no function, as no
                // auxiliary function stands without a main.
                AssignModeParam::Append if !added_part::has_main(tx, *d) => {
                    if tx.require::<Device>(*d)?.own_part().is_none() {
                        tx.update::<Device>(*d, |dev| dev.parts.push(new_use(qty, None)))?
                    } else {
                        added_part::add_use(tx, *d, part_ref.clone(), qty)?;
                        notices.push(text!(
                            "notice-part-added",
                            crate::words::part_use(tx, &part_ref),
                            crate::words::device(tx, *d)
                        ));
                    }
                }
                AssignModeParam::Append => {
                    let n = added_part::add_use(tx, *d, part_ref.clone(), qty)?;
                    let made = added_part::make_functions(tx, *d, self.part, n)?;
                    notices.push(text!(
                        "notice-part-added",
                        crate::words::part_use(tx, &part_ref),
                        crate::words::device(tx, *d)
                    ));
                    notices.extend(added_part::name_pins(tx, *d, &made)?);
                }
                AssignModeParam::ReplaceAll => {
                    tx.update::<Device>(*d, |dev| dev.parts = vec![new_use(qty, None)])?
                }
                AssignModeParam::Replace | AssignModeParam::ReplaceEverywhere => {
                    let mut parts = tx.require::<Device>(*d)?.parts.clone();
                    match self.from {
                        Some(from) => {
                            for u in parts.iter_mut().filter(|u| u.part.copy == from && named(u)) {
                                *u = replaced(*d, u);
                            }
                        }
                        // The device's own part: its own use replaced in its place, or one given; its added parts stay.
                        None => match parts.iter_mut().find(|u| u.added.is_none()) {
                            Some(u) => *u = replaced(*d, u),
                            None => parts.push(new_use(qty, None)),
                        },
                    }
                    // A device holds a part as its own once (EW-INV-027): a use without a number does not take the
                    // part another use without a number holds. The refusal names the device and the part, no
                    // parameter: the window says it as it stands.
                    let own = parts
                        .iter()
                        .filter(|u| u.added.is_none() && u.part.copy == self.part);
                    if own.count() > 1 {
                        return Err(CmdError::rejected(
                            name,
                            text!(
                                "refusal-assign-own-twice",
                                crate::words::device(tx, *d),
                                crate::words::part(tx, self.part)
                            ),
                        ));
                    }
                    // The added parts taken off in the same step: their functions and placements go with them in the
                    // normalisers, as Remove part takes one off.
                    parts.retain(|u| {
                        !u.added
                            .is_some_and(|added| self.take_off.contains(&TakeOff { device: *d, added }))
                    });
                    tx.update::<Device>(*d, |dev| dev.parts = parts)?
                }
            }
            // The own part chosen again: a device that had it before its functions were its part's (one imported by an
            // earlier version) gets what it lacks of them (doc 07 §3.3 rule 3).
            if self.mode != AssignModeParam::Append && own_before == Some(self.part) {
                let dev = tx.require::<Device>(*d)?;
                crate::normalise::part_functions::take_entries(tx, &dev)?;
            }
            // A cable takes its cores from its own part (`Device::own_part`): only where that use changed, never from an
            // added part.
            let own_after = tx.require::<Device>(*d)?.own_part().map(|u| u.part.copy);
            if let Some(own) = own_after.filter(|_| own_after != own_before) {
                // A cabinet, its plate and a cable are what their records make them: each takes a part of that kind.
                let copy = tx.require::<LibCopy<Part>>(own)?;
                if let Some(why) = ew_derive::kind_misfit(&ew_derive::Q::new(tx.base_model()), *d, &copy.item)
                {
                    return Err(CmdError::rejected(name, why));
                }
                crate::commands::terminal::cores_from_part(tx, *d, own)?;
            }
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
        // A strip whose terminal the change widened pushes as a growing strip does: the normaliser `part_placements`
        // pushes it, as after any change of a device's parts.
        // A device's bus symbol drawn by another part: its bus lines follow its sockets, and a line at a socket the new
        // part has not is said.
        let lost = crate::commands::box_follow::follow_bus_symbols_of(tx, &self.devices)?.lost;
        let mut outcome = Outcome::primary((Kind::Device, self.devices[0].cast()));
        outcome.notices = notices;
        for (variant, devices) in variants_lost {
            let more = devices.len().saturating_sub(NAMED_WIRES);
            let mut named: Vec<ew_l10n::TextArg> = (devices.into_iter().take(NAMED_WIRES))
                .map(|d| crate::words::device(tx, d))
                .collect();
            if more > 0 {
                named.push(text!("notice-part-wires-more", more.to_string()).into());
            }
            outcome.notices.push(text!(
                "notice-part-variant-lost",
                crate::words::and_list(named),
                variant,
                crate::words::part(tx, self.part)
            ));
        }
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

/// How many wires a notice of [`restyled_wires`] names, and how many devices one of a variant lost; the rest are
/// counted.
const NAMED_WIRES: usize = 6;

/// The wires whose derived size or colour the transaction changed, one notice per change ("With the new part, 2.5 mm²
/// DBU becomes 1 mm² DBU on wires 102.1, 102.2 and 102.3"), in the order of the change's words. A part's rating sizes
/// the wires it protects and its pins' roles type their potentials (doc 08 §4.2), so a part change restyles wires it
/// does not touch, and the lists' wire rows and ferrules with them: said where the part changes (`part.assign`, a
/// device's parts set in Properties, `part.edit_copy`, `library.update`) with `by_part`, and where a device's own
/// technical value changes (its Rated current typed in Properties) without. A protective device whose rating rose says
/// too which wires before it are now too thin for it, where nothing protects them. A wire is named by its wire number. With
/// `by_part`, the cores of a cable that take another size from its part ([`crate::commands::terminal::cores_from_part`])
/// are said too, a notice per cable and change, each core by its designation.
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
    let now = ew_derive::Q::new(tx.planning_model()?);
    let after = looks(&now);
    let raised = ew_derive::raised_ratings(&base, &now);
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
    let named = |mut names: Vec<String>| {
        names.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        let more = names.len().saturating_sub(NAMED_WIRES);
        let mut named: Vec<ew_l10n::TextArg> = names
            .into_iter()
            .take(NAMED_WIRES)
            .map(ew_l10n::TextArg::Plain)
            .collect();
        if more > 0 {
            named.push(text!("notice-part-wires-more", more.to_string()).into());
        }
        crate::words::and_list(named)
    };
    let mut thin = Vec::new();
    for r in raised {
        let wires: Vec<String> = (r.wires.iter())
            .filter_map(|w| Some(numbers.number(*w)?.label.clone()))
            .collect();
        if !wires.is_empty() {
            let device = crate::words::device(tx, r.device);
            let current = r.current.to_string();
            thin.push(text!("notice-wires-before-thin", named(wires), device, current));
        }
    }
    let mut out: Vec<ew_l10n::Text> = changes
        .into_iter()
        .map(|((was, now), wires)| {
            if by_part {
                text!("notice-part-wires", named(wires), was, now)
            } else {
                text!("notice-rating-wires", named(wires), was, now)
            }
        })
        .collect();
    if by_part {
        let mut cores: BTreeMap<(Id<Device>, String, String), Vec<String>> = BTreeMap::new();
        for core in tx.iter::<ew_schema::Conductor>() {
            let size = |c: &ew_schema::Conductor| c.csa.as_ref().and_then(ew_derive::text::csa_with_unit);
            let Some(was) = base
                .table::<ew_schema::Conductor>()
                .get(core.id)
                .and_then(|c| size(c))
            else {
                continue;
            };
            if let Some(now) = size(&core).filter(|now| *now != was) {
                (cores.entry((core.cable, was, now)).or_default()).push(core.core.as_str().to_owned());
            }
        }
        out.extend(cores.into_iter().map(|((cable, was, now), cores)| {
            text!(
                "notice-part-cores",
                named(cores),
                was,
                now,
                crate::words::device(tx, cable)
            )
        }));
    }
    out.extend(thin);
    Ok(out)
}
