// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `rep.join_device` (`JoinDevice`, FR-DEV-038): a placed representation re-targeted to another
//! device after placing, its wires kept.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{
    Bond, Channel, Connection, ContactKind, Device, DeviceLink, DeviceState, Endpoint, FnDef, FnRole,
    Function, FunctionKind, Kind, LibCopy, MediumDef, Part, PotentialDef, Representation, TagScheme,
    TemplateFn,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::commands::added_part;
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use ew_l10n::Text;

/// Whether the first part use of `device` whose part has bus ports has one that no function of the device carries (by
/// interface and port label), as normaliser N5 pairs them.
fn has_free_bus_port(tx: &TxBuilder<'_>, device: &Device) -> bool {
    let Some(ports) = device.parts.iter().find_map(|u| {
        tx.get::<LibCopy<Part>>(u.part.copy)
            .and_then(|p| p.item.sections.bus.clone())
            .filter(|b| !b.ports.is_empty())
            .map(|b| b.ports)
    }) else {
        return false;
    };
    let carried: Vec<(ew_mltext::Ident, Option<ew_mltext::Ident>)> = tx
        .functions_of_device(device.id)
        .into_iter()
        .filter_map(|f| tx.get::<Function>(f).and_then(|f| f.bus_port.clone()))
        .map(|p| (p.interface, p.port_label))
        .collect();
    ports.iter().any(|p| {
        !carried
            .iter()
            .any(|(i, l)| *i == p.interface && *l == p.port_label)
    })
}

/// Which device a function of a FnDef joins as a new auxiliary function, where the device has no unplaced function of
/// the FnDef (a slot, which any function of the FnDef fills). Derived from the FnDef's contact kind and category; no
/// stored member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JoinClass {
    /// A contact (NO, NC, change-over): any device but a terminal, a strip or a cable.
    Contact,
    /// A bus port: a device whose bus part has a port that no function of the device carries yet (normaliser N5 then
    /// gives the joined function that port).
    BusPort,
    /// Another function a device takes as a second symbol of its own (a supply drawn once for its input and once for
    /// its outputs, an element brought in from another program): any device but a terminal, a strip or a cable.
    Own,
    /// A terminal (it goes into a strip), an interruption point, a graphic or an external reference: no device.
    None,
}

impl JoinClass {
    /// The class of FnDef `def`: its contact kind first, then its category.
    pub fn of(def: &FnDef) -> Self {
        match def.contact_kind {
            ContactKind::No | ContactKind::Nc | ContactKind::Co => Self::Contact,
            ContactKind::BusPort => Self::BusPort,
            _ if matches!(
                def.category.0.as_str(),
                "Terminal" | "TerminalEarth" | "InterruptionPoint" | "Graphic" | "ExternalReference"
            ) =>
            {
                Self::None
            }
            _ => Self::Own,
        }
    }
}

/// Whether `target` takes no further function, whatever its kind: a terminal, a strip or a cable (doc 06 §3.3, the one
/// rule of the join; a terminal still joins another terminal as its next level).
pub fn takes_no_function(target: &Device) -> bool {
    target.aspects.terminal.is_some() || target.aspects.strip.is_some() || target.aspects.cable.is_some()
}

/// The refusal of a target that takes no further function ([`takes_no_function`]), in words: "-X1 is a terminal: it
/// takes no further function. Place the symbol as a device of its own."
fn takes_no_function_text(tx: &TxBuilder<'_>, target: &Device) -> Option<Text> {
    let tag = crate::words::device(tx, target.id);
    if target.aspects.terminal.is_some() {
        Some(text!("refusal-join-target-terminal", tag))
    } else if target.aspects.strip.is_some() {
        Some(text!("refusal-join-target-strip", tag))
    } else if target.aspects.cable.is_some() {
        Some(text!("refusal-join-target-cable", tag))
    } else {
        None
    }
}

/// Whether a function's FnDef `def` is a contact (NO, NC, change-over).
fn is_contact(def: &FnDef) -> bool {
    matches!(
        def.contact_kind,
        ContactKind::No | ContactKind::Nc | ContactKind::Co
    )
}

/// How the source device of a join goes along (doc 06 §3.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JoinWay {
    /// The device has no part: its function fills a slot of the target, else moves as a new auxiliary function.
    Function,
    /// The device has a part and joins whole (the symbol draws its main function, or it has no function that is not
    /// a contact): each part use becomes an added part of the target, all its functions move with it.
    Whole,
    /// The device has a part and the symbol draws a spare function (a contactor's contact): only that function moves,
    /// as in the first way; the device and its part go.
    Spare,
}

impl JoinWay {
    /// How `device` goes along when its function `drawn` joins another device; `fndefs` gives a function's FnDef copy.
    pub fn of<'a>(
        device: &Device,
        drawn: &Function,
        functions: impl IntoIterator<Item = &'a Function>,
        fndef: impl Fn(Id<FnDef>) -> Option<FnDef>,
    ) -> Self {
        if device.parts.is_empty() {
            return Self::Function;
        }
        let only_contacts = functions
            .into_iter()
            .all(|f| fndef(f.def).is_some_and(|d| is_contact(&d)));
        if drawn.role == FnRole::Main || only_contacts {
            Self::Whole
        } else {
            Self::Spare
        }
    }
}

/// The order a device's free slots (its unplaced normal functions of one FnDef) are filled in, one key for the join and
/// for the window that names the slot before it runs (doc 06 §3.3): the device's own functions first, then by
/// added-part number, template entry and ID.
pub fn slot_order(function: &Function) -> (Option<u16>, u16, Id<Function>) {
    (
        function.added,
        function.template_entry.unwrap_or(u16::MAX),
        function.id,
    )
}

/// `rep.join_device` (`JoinDevice`): the placed representation `rep` joins `device` in one
/// transaction, at the same page, position and orientation, its wires kept (doc 06 §3.3).
///
/// A representation of a **terminal** joins another terminal of its strip as that terminal's next level, the whole
/// terminal with it (doc 08 §6.3; `join_level`). Otherwise the representation's device (the source) goes along by
/// [`JoinWay`]:
///
/// - **Without a part.** When `device` has an unplaced normal function of the representation's FnDef (a slot; the first
///   by [`slot_order`]: the device's own before an added part's), the representation draws that function, which keeps
///   its role, template entry and added part; every connection, potential definition, bond and channel binding or
///   target at the old function moves to it, CP for CP, and the representation's pin map follows. Else the function
///   moves to `device` as an auxiliary function (no template entry, no added part); its record, its CP overrides and everything
///   attached to it stay.
/// - **Whole** (a part, and the symbol draws the main function or the device has only contacts: an add-on block by
///   any contact, an add-on pole or a second contactor by its main symbol). Each part use of the source becomes an
///   added part of `device` with a new number (`PartUse.added`); every function of the source moves with it as an
///   auxiliary function carrying that number, drawn and wired ones too, records and wires kept; the source's layout
///   placements and accessory choices move with the use. No slot is filled. `device`'s main function, own part and
///   tag do not change.
/// - **A spare function** (a part, and the symbol draws a contactor's contact): as without a part; the source's part
///   goes with it. Refused where anything else of the source is drawn or wired.
///
/// Where a new auxiliary function or an added part's functions print a pin name `device` prints already, they are
/// named in the same step (13-14 becomes 23-24, 1 and 2 become 1.1 and 1.2); a slot fill renames nothing, a name the
/// person gave is kept. The source device is removed in every way; what it carries besides (its function text, process
/// tag, structure, frozen tag and its other non-default members; in the slot case the old function's CP overrides and
/// its other own members; a part that does not move) goes with it, and the outcome's notices name each dropped member
/// and the part that is now `device`'s. A main function never lands on a device that has one (EW-INV-002).
///
/// Which devices take a function: any device but a terminal, a strip or a cable; a bus port only a device with a free
/// port; a terminal, an interruption point, a graphic or an external reference no device ([`JoinClass`]). Refused,
/// with the pointer: a representation that draws not exactly one normal function of a device, or whose device is a
/// strip, or whose function has another representation (without a part), or whose device takes part in a device link,
/// which the join would lose (`/rep`); the representation's own device (`/device`); a device that takes no further
/// function (`/device`, "-X1 is a terminal: …"); a connected CP the function would no longer have on `device`
/// (`/device`). Interactive. Outcome: the representation.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinDevice {
    /// The placed representation.
    #[schemars(with = "UuidS")]
    pub rep: Id<Representation>,
    /// The device it joins.
    #[schemars(with = "UuidS")]
    pub device: Id<Device>,
}

/// The FnDef copy a template entry names.
fn entry_def(t: &TemplateFn) -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
}

/// The non-default members of the source device that its removal drops, in record order, as the user reads them. Its
/// kind and structure count only where they differ from the target's (the representation reads the target's
/// afterwards).
pub(super) fn dropped_device_members(device: &Device, target: &Device) -> Vec<Text> {
    let mut out = Vec::new();
    let tag = &device.tag;
    if tag.scheme != TagScheme::Default {
        out.push(text!("notice-member-numbering-scheme"));
    }
    if tag.frozen.is_some() {
        out.push(text!("notice-member-frozen-tag"));
    }
    if device.kind.is_some() && device.kind != target.kind {
        out.push(text!("notice-member-kind"));
    }
    if device.parent.is_some() {
        out.push(text!("notice-member-parent"));
    }
    if device.position.is_some() {
        out.push(text!("notice-member-position"));
    }
    if !device.structure.is_empty() && device.structure != target.structure {
        out.push(text!("notice-member-structure"));
    }
    if !device.function_text.is_empty() {
        out.push(text!("notice-member-function-text"));
    }
    if device.process_tag.is_some() {
        out.push(text!("notice-member-process-tag"));
    }
    if !device.tech_data.is_empty() {
        out.push(text!("notice-member-tech-data"));
    }
    if device.state != DeviceState::Used {
        out.push(text!("notice-member-state"));
    }
    if device.source_ref.is_some() {
        out.push(text!("notice-member-import-reference"));
    }
    let a = &device.aspects;
    if a.cable.is_some() {
        out.push(text!("notice-member-cable"));
    }
    if a.assembly.is_some() {
        out.push(text!("notice-member-assembly"));
    }
    if a.plc_station.is_some() {
        out.push(text!("notice-member-plc-station"));
    }
    if a.plc_module.is_some() {
        out.push(text!("notice-member-plc-module"));
    }
    if !device.extra.is_empty() || !tag.extra.is_empty() {
        out.push(text!("notice-member-unknown"));
    }
    out
}

/// The own members of the old function that the slot case drops (its record goes; the slot keeps its own).
pub(super) fn dropped_function_members(function: &Function) -> Vec<Text> {
    let mut out = Vec::new();
    if !function.cp_overrides.is_empty() {
        out.push(text!("notice-member-cp-overrides"));
    }
    if function.source_ref.is_some() {
        out.push(text!("notice-member-import-reference"));
    }
    if !function.extra.is_empty() {
        out.push(text!("notice-member-unknown"));
    }
    out
}

/// Member names in a sentence (`a`, `a and b`, `a, b and c`), and whether they take a plural verb: more than one, or
/// one whose name is a plural.
pub(super) fn listed(items: Vec<Text>) -> (ew_l10n::TextArg, bool) {
    let plural = items.len() > 1
        || items.iter().any(|t| {
            matches!(
                t.key(),
                "notice-member-unknown" | "notice-member-cp-overrides" | "notice-member-unplaced-functions"
            )
        });
    (
        crate::words::and_list(items.into_iter().map(Into::into).collect()),
        plural,
    )
}

/// Whether `device` is a terminal or a strip.
fn terminal_or_strip(device: &Device) -> bool {
    device.aspects.terminal.is_some() || device.aspects.strip.is_some()
}

/// Moves every connection, potential definition, medium definition, bond and channel binding or target at function `from` (whose CPs are
/// `cps`) to function `to`: CP `i` of `from` becomes CP `idx(i)` of `to`.
pub(super) fn move_attached(
    tx: &mut TxBuilder<'_>,
    from: Id<Function>,
    cps: &BTreeSet<u16>,
    to: Id<Function>,
    idx: &dyn Fn(u16) -> u16,
) -> Result<(), CmdError> {
    let map = |e: &Endpoint| match e {
        Endpoint::Cp(g, i) if *g == from => Endpoint::Cp(to, idx(*i)),
        other => other.clone(),
    };
    for c in tx.connections_of_function(from) {
        tx.update::<Connection>(c, |c| {
            c.a = map(&c.a);
            c.b = map(&c.b);
        })?;
    }
    let (mut defs, mut media, mut bonds) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for i in cps {
        let at = EndpointKey::Cp(from, *i);
        defs.extend(tx.potential_defs_at(at));
        media.extend(tx.medium_defs_at(at));
        bonds.extend(tx.bonds_at(at));
    }
    for d in defs {
        tx.update::<PotentialDef>(d, |d| d.at = map(&d.at))?;
    }
    for d in media {
        tx.update::<MediumDef>(d, |d| d.at = map(&d.at))?;
    }
    for b in bonds {
        tx.update::<Bond>(b, |b| {
            b.a = map(&b.a);
            b.b = map(&b.b);
        })?;
    }
    let channels: Vec<Id<Channel>> = tx
        .iter::<Channel>()
        .into_iter()
        .filter(|c| c.target == Some(from) || matches!(c.binding, Some(Endpoint::Cp(g, _)) if g == from))
        .map(|c| c.id)
        .collect();
    for c in channels {
        tx.update::<Channel>(c, |c| {
            c.binding = c.binding.as_ref().map(map);
            if c.target == Some(from) {
                c.target = Some(to);
            }
        })?;
    }
    Ok(())
}

/// The refusal of a representation that cannot join, with the reason.
fn not_eligible<T>(why: Text) -> Result<T, CmdError> {
    Err(CmdError::invalid_params(
        JoinDevice::NAME,
        "/rep",
        text!("refusal-join-not-eligible", why),
    ))
}

impl Command for JoinDevice {
    const NAME: &'static str = "rep.join_device";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let rep = tx.require::<Representation>(self.rep)?;
        let [function] = rep.functions.as_slice() else {
            return not_eligible(text!("refusal-join-not-one-function"));
        };
        let function = *function;
        let f = tx.require::<Function>(function)?;
        if f.kind != FunctionKind::Normal {
            return not_eligible(text!("refusal-join-ip-or-box"));
        }
        let Some(source) = f.device else {
            return not_eligible(text!("refusal-join-no-device"));
        };
        let source_device = tx.require::<Device>(source)?;
        // A terminal joins a terminal of its strip as that one's next level (doc 08 §6.3).
        if source_device.aspects.terminal.is_some() {
            return super::join_level::join_level(tx, self.rep, &source_device, self.device);
        }
        if terminal_or_strip(&source_device) {
            return not_eligible(text!("refusal-join-terminal"));
        }
        let others: Vec<Id<Function>> = tx
            .functions_of_device(source)
            .into_iter()
            .filter(|g| *g != function)
            .collect();
        let way = {
            let all: Vec<std::sync::Arc<Function>> = tx
                .functions_of_device(source)
                .into_iter()
                .filter_map(|g| tx.get::<Function>(g))
                .collect();
            JoinWay::of(&source_device, &f, all.iter().map(AsRef::as_ref), |d| {
                tx.get::<LibCopy<FnDef>>(d).map(|c| c.item.clone())
            })
        };
        self.check_source_may_go(tx, function, &source_device, &others, way)?;
        let target = tx.require::<Device>(self.device)?;
        if way == JoinWay::Whole {
            return self.join_whole(tx, &source_device, &target, &f, &others);
        }
        // A slot of the FnDef first, in the order the window names them ([`slot_order`]).
        let slot = tx
            .functions_of_device(self.device)
            .into_iter()
            .filter_map(|s| tx.get::<Function>(s))
            .filter(|r| {
                r.def == f.def && r.kind == FunctionKind::Normal && tx.reps_of_function(r.id).is_empty()
            })
            .map(|r| slot_order(&r))
            .min()
            .map(|(.., s)| s);
        if slot.is_none() {
            self.check_takes_fndef(tx, &f, &target)?;
        }
        // The function the representation draws afterwards, as it will be.
        let after = match slot {
            Some(s) => (*tx.require::<Function>(s)?).clone(),
            None => {
                let mut moved = (*f).clone();
                moved.device = Some(self.device);
                moved.role = FnRole::Aux;
                moved.template_entry = None;
                moved.added = None;
                moved
            }
        };
        let fn_cps = self.check_attached_cps_stay(tx, &f, &source_device, &after, &target)?;
        let mut notices = Vec::new();
        match slot {
            Some(slot) => {
                // The pin map keeps its keys (the symbol CPs): only the function it names changes.
                let pins: Vec<ew_schema::PinMapEntry> = rep
                    .pin_map
                    .iter()
                    .map(|p| {
                        let mut p = p.clone();
                        if p.function == function {
                            p.function = slot;
                        }
                        p
                    })
                    .collect();
                let pins = ew_schema::KeyedList::from_vec(pins)
                    .map_err(|e| CmdError::internal(format!("{}: the pin map: {e}", Self::NAME)))?;
                tx.update::<Representation>(self.rep, |r| {
                    r.functions = vec![slot];
                    r.pin_map = pins;
                })?;
                move_attached(tx, function, &fn_cps, slot, &|i| i)?;
            }
            None => {
                tx.put(after);
                notices.extend(added_part::name_pins(tx, self.device, &[function])?);
            }
        }
        // The emptied source device goes (in the slot case with the old function, which nothing names now); the
        // notices name what goes with them.
        let mut outcome = Outcome::primary((Kind::Representation, self.rep.cast()));
        outcome.notices = dropped_notices(&source_device, &target, &f, !others.is_empty(), slot.is_some());
        // The source's parts go with it (a contactor whose spare contact moved alone): said by its tag and their numbers.
        if !source_device.parts.is_empty() {
            let parts: Vec<ew_l10n::TextArg> = (source_device.parts.iter())
                .map(|u| crate::words::part(tx, u.part.copy))
                .collect();
            let many = parts.len() > 1;
            let (who, list) = (crate::words::device(tx, source), crate::words::and_list(parts));
            outcome.notices.push(if many {
                text!("notice-join-part-gone-many", who, list)
            } else {
                text!("notice-join-part-gone-one", who, list)
            });
        }
        outcome.notices.extend(notices);
        tx.delete((Kind::Device, source.cast()))?;
        Ok(outcome)
    }
}

impl JoinDevice {
    /// The source device may go with the join: it takes part in no device link and is not the target. Unless it joins
    /// whole, the representation is its function's only one and the device's other functions are neither drawn nor
    /// wired (they go with it); a device that joins whole takes them along.
    fn check_source_may_go(
        &self,
        tx: &TxBuilder<'_>,
        function: Id<Function>,
        source_device: &Device,
        others: &[Id<Function>],
        way: JoinWay,
    ) -> Result<(), CmdError> {
        let source = source_device.id;
        if way != JoinWay::Whole {
            for g in others {
                let other = tx.require::<Function>(*g)?;
                let attached = !tx.reps_of_function(*g).is_empty()
                    || !tx.connections_of_function(*g).is_empty()
                    || crate::commands::common::function_cp_indices(tx, &other, source_device)
                        .iter()
                        .any(|i| {
                            let at = EndpointKey::Cp(*g, *i);
                            !tx.potential_defs_at(at).is_empty()
                                || !tx.medium_defs_at(at).is_empty()
                                || !tx.bonds_at(at).is_empty()
                                || !tx.channels_at_cp(*g, *i).is_empty()
                        });
                if attached && way == JoinWay::Spare {
                    return Err(CmdError::invalid_params(
                        Self::NAME,
                        "/rep",
                        text!("refusal-join-spare-other", crate::words::device(tx, source)),
                    ));
                }
                if attached {
                    return not_eligible(text!("refusal-join-other-function"));
                }
            }
            if tx.reps_of_function(function) != [self.rep] {
                return not_eligible(text!("refusal-join-other-rep"));
            }
        }
        // The join removes the source device, and its device links with it (they cascade): refused, not lost.
        if let Some(link) = tx
            .iter::<DeviceLink>()
            .into_iter()
            .filter(|l| l.from == source || l.to == source)
            .min_by_key(|l| l.id)
        {
            let other = if link.from == source { link.to } else { link.from };
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/rep",
                text!("refusal-join-device-link", crate::words::device(tx, other)),
            ));
        }
        if self.device == source {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/device",
                text!("refusal-join-same-device", crate::words::device(tx, source)),
            ));
        }
        Ok(())
    }

    /// `target` takes a further function of `f`'s FnDef ([`takes_no_function`], [`JoinClass`]): any device but a
    /// terminal, a strip or a cable; a bus port a device with a free port; a terminal, an interruption point, a graphic
    /// or an external reference none (a FnDef the project does not hold is of that class).
    fn check_takes_fndef(&self, tx: &TxBuilder<'_>, f: &Function, target: &Device) -> Result<(), CmdError> {
        if let Some(why) = takes_no_function_text(tx, target) {
            return Err(CmdError::invalid_params(Self::NAME, "/device", why));
        }
        let class = tx
            .get::<LibCopy<FnDef>>(f.def)
            .map_or(JoinClass::None, |d| JoinClass::of(&d.item));
        let refusal = match class {
            JoinClass::Contact | JoinClass::Own => return Ok(()),
            JoinClass::BusPort if has_free_bus_port(tx, target) => return Ok(()),
            JoinClass::BusPort => text!("refusal-join-no-free-port"),
            JoinClass::None => text!("refusal-join-no-device-function"),
        };
        let fndef_words = tx.get::<LibCopy<FnDef>>(f.def).map_or_else(
            || ew_derive::text::record(ew_schema::Kind::Fndef),
            |d| {
                let key = d.item.meta.key.as_ref().map(ToString::to_string);
                crate::words::copy(tx, ew_schema::Kind::Fndef, key, &d.version)
            },
        );
        Err(CmdError::invalid_params(
            Self::NAME,
            "/device",
            text!(
                "refusal-join-no-function",
                crate::words::device(tx, self.device),
                fndef_words,
                refusal
            ),
        ))
    }

    /// The join of a source device that joins whole ([`JoinWay::Whole`]): each of its part uses becomes an added part
    /// of the target with a new number, its functions move with the use they follow (a function that follows none,
    /// with the device's own part), its placements and accessory choices with it; the source goes.
    fn join_whole(
        &self,
        tx: &mut TxBuilder<'_>,
        source_device: &Device,
        target: &Device,
        f: &Function,
        others: &[Id<Function>],
    ) -> Result<Outcome, CmdError> {
        self.check_takes_fndef(tx, f, target)?;
        // The numbers the source's uses take on the target, in their order.
        let mut target_after = target.clone();
        let mut numbers: Vec<u16> = Vec::new();
        for u in &source_device.parts {
            let n = added_part::free_number(&target_after);
            target_after.parts.push(ew_schema::PartUse {
                added: Some(n),
                ..u.clone()
            });
            numbers.push(n);
        }
        let own = source_device
            .parts
            .iter()
            .position(|u| u.added.is_none())
            .unwrap_or(0);
        let copies: Vec<(usize, Option<u16>, std::sync::Arc<LibCopy<Part>>)> = (source_device.parts.iter())
            .enumerate()
            .filter_map(|(i, u)| tx.get::<LibCopy<Part>>(u.part.copy).map(|c| (i, u.added, c)))
            .collect();
        let mut groups: std::collections::BTreeMap<u16, Vec<Id<Function>>> =
            std::collections::BTreeMap::new();
        for g in std::iter::once(f.id).chain(others.iter().copied()) {
            let func = tx.require::<Function>(g)?;
            let follows = ew_schema::template_entry_of_function(
                copies.iter().map(|(i, a, c)| (*i, *a, &c.item)),
                func.added,
                func.template_entry,
                |t| entry_def(t) == func.def,
            )
            .map_or(own, |(i, _, _)| i);
            groups.entry(numbers[follows]).or_default().push(g);
        }
        let mut after = f.clone();
        after.device = Some(self.device);
        after.role = FnRole::Aux;
        after.added = groups.iter().find(|(_, v)| v.contains(&f.id)).map(|(n, _)| *n);
        self.check_attached_cps_stay(tx, f, source_device, &after, &target_after)?;
        let parts = target_after.parts.clone();
        // A device holds one choice per accessory: the target's stays where both chose otherwise, which a notice says.
        let mut choices = target.accessory_choices.clone();
        let mut overruled = Vec::new();
        for c in &source_device.accessory_choices {
            match choices.iter().find(|x| x.of == c.of) {
                None => choices.push(c.clone()),
                Some(kept) if kept.part != c.part => overruled.push(c.of),
                Some(_) => {}
            }
        }
        tx.update::<Device>(self.device, |d| {
            d.parts = parts;
            d.accessory_choices = choices;
        })?;
        for (n, functions) in &groups {
            added_part::adopt(tx, self.device, functions, Some(*n))?;
        }
        // The source's placements realise its parts on the target now, each the added part its use became (its number);
        // one of its own part says so.
        // What each of the source's placements stands for (`realised_in_tx`: its use and part; the own place without a
        // part none), read before any moves.
        let moving: Vec<_> = (tx.placements_of_device(source_device.id).into_iter())
            .filter_map(|p| tx.get::<ew_schema::Placement>(p).map(|row| (p, row)))
            .map(|(p, row)| {
                let stands = crate::commands::layout::realised_in_tx(tx, source_device, &row);
                (p, stands)
            })
            .collect();
        for (p, stands) in moving {
            let part = stands.part;
            let added = stands.realised.index().map(|i| numbers[i]);
            tx.update::<ew_schema::Placement>(p, |pl| {
                pl.device = self.device;
                pl.part = part;
                pl.added = added;
            })?;
        }
        let mut outcome = Outcome::primary((Kind::Representation, self.rep.cast()));
        outcome.notices = dropped_notices(source_device, target, f, false, false);
        for of in overruled {
            outcome.notices.push(text!(
                "notice-join-accessory-choice",
                crate::words::device(tx, source_device.id),
                crate::words::part(tx, of),
                crate::words::device(tx, self.device)
            ));
        }
        for u in &source_device.parts {
            outcome.notices.push(text!(
                "notice-part-added",
                crate::words::part(tx, u.part.copy),
                crate::words::device(tx, self.device)
            ));
        }
        for functions in groups.values() {
            outcome
                .notices
                .extend(added_part::name_pins(tx, self.device, functions)?);
        }
        tx.delete((Kind::Device, source_device.id.cast()))?;
        Ok(outcome)
    }

    /// Every attached CP of the function must exist on the function as it will be (the same FnDef, so the indices
    /// line up unless a part's template draws other CPs). The function's CPs on its source device.
    fn check_attached_cps_stay(
        &self,
        tx: &TxBuilder<'_>,
        f: &Function,
        source_device: &Device,
        after: &Function,
        target: &Device,
    ) -> Result<BTreeSet<u16>, CmdError> {
        let function = f.id;
        let now = crate::commands::common::function_cp_indices(tx, after, target);
        let mut attached: BTreeSet<u16> = BTreeSet::new();
        for c in tx.connections_of_function(function) {
            if let Some(c) = tx.get::<Connection>(c) {
                for e in [&c.a, &c.b] {
                    if let Endpoint::Cp(g, i) = e
                        && *g == function
                    {
                        attached.insert(*i);
                    }
                }
            }
        }
        let fn_cps = crate::commands::common::function_cp_indices(tx, f, source_device);
        for i in &fn_cps {
            let at = EndpointKey::Cp(function, *i);
            if !tx.potential_defs_at(at).is_empty()
                || !tx.medium_defs_at(at).is_empty()
                || !tx.bonds_at(at).is_empty()
                || !tx.channels_at_cp(function, *i).is_empty()
            {
                attached.insert(*i);
            }
        }
        let lost: Vec<String> = attached.difference(&now).map(u16::to_string).collect();
        if !lost.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/device",
                text!(
                    "refusal-join-cp-connected",
                    crate::words::device(tx, self.device),
                    lost.join(", ")
                ),
            ));
        }
        Ok(fn_cps)
    }
}

/// The notices that name what goes with the emptied source device (its members, its unplaced functions) and, in the
/// slot case, with the old function; its parts are said by number where they go ([`JoinDevice::run`]).
fn dropped_notices(
    source_device: &Device,
    target: &Device,
    f: &Function,
    others: bool,
    slot: bool,
) -> Vec<Text> {
    let mut notices = Vec::new();
    let mut device_members = dropped_device_members(source_device, target);
    if others {
        device_members.push(text!("notice-member-unplaced-functions"));
    }
    if !device_members.is_empty() {
        notices.push(match listed(device_members) {
            (words, false) => text!("notice-join-device-dropped-one", words),
            (words, true) => text!("notice-join-device-dropped-many", words),
        });
    }
    if slot {
        let function_members = dropped_function_members(f);
        if !function_members.is_empty() {
            notices.push(match listed(function_members) {
                (words, false) => text!("notice-join-function-dropped-one", words),
                (words, true) => text!("notice-join-function-dropped-many", words),
            });
        }
    }
    notices
}

#[cfg(test)]
mod tests {
    use super::JoinClass;

    /// The join class of every contact kind and of the categories that join no device: a contact's kind decides
    /// before its category; a terminal-kind function of another category (a lamp drawn with terminal CPs) is the
    /// device's own.
    #[test]
    fn each_fndef_has_the_join_class_of_its_cases() {
        let class = |kind: &str, category: &str| {
            let def: ew_schema::FnDef = serde_json::from_value(serde_json::json!({
                "category": [category, "x", "y"],
                "contact_kind": kind,
            }))
            .expect("a FnDef");
            JoinClass::of(&def)
        };
        for kind in ["no", "nc", "co"] {
            assert_eq!(class(kind, "Terminal"), JoinClass::Contact, "{kind}");
        }
        assert_eq!(class("bus_port", "InterruptionPoint"), JoinClass::BusPort);
        for kind in ["coil", "pole", "terminal", "black_box", "plc_io", "valve"] {
            assert_eq!(class(kind, "Lamp"), JoinClass::Own, "{kind}");
        }
        for category in [
            "Terminal",
            "TerminalEarth",
            "InterruptionPoint",
            "Graphic",
            "ExternalReference",
        ] {
            assert_eq!(class("terminal", category), JoinClass::None, "{category}");
        }
    }
}
