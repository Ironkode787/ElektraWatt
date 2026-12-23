// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a PLC channel dropped on a field device can do (doc 10 §3.3, FR-PLC-020): the reads behind the PLC
//! navigator's drop when the connection point under it is not on the channel's card. `plc.bind_channel` binds a
//! channel to a pin of its card or to the coil of a valve on it, and nothing else; the window reaches a field device
//! in the model's own terms:
//!
//! - a device **wired** to a channel pin of the card (through terminals: one potential, [`ew_derive::Potentials`])
//!   binds the channel to that card pin;
//! - a device not wired to the card, when the card serves valve positions (its part has a solenoid-position map,
//!   doc 10 §2.6) and the device has no parent, is **attached** to the card at its first free position
//!   (`assembly.attach`) and then bound where it was dropped;
//! - **neither** is refused in words.
//!
//! The shell asks before it commits; the commands decide.

use std::collections::BTreeSet;

use ew_derive::{
    ChannelAddr, ChannelAddresses, ChannelsByCp, CpRef, FunctionCps, PotentialPartition, Q, channel_pin,
    cp_label, module_part, short_tag,
};
use ew_ids::{Id, Uuid};
use ew_schema::{Channel, Device, Function};

use crate::Session;

/// A channel pin of a card that a dropped device is wired to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CardPin {
    /// The card's function that has the pin.
    pub function: Uuid,
    /// The pin's CP index.
    pub idx: u16,
    /// The pin's label (`-101A3:4`; `cp_label`).
    pub label: String,
}

/// What a channel dropped on a CP off its card can do ([`Session::off_card_bind`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OffCardBind {
    /// The dropped device is wired to these channel pins of the card (one or more, in pin order): the channel binds
    /// the pin, when there is exactly one.
    Wired {
        /// The dropped device's tag (`-1S1`).
        device: String,
        /// The card's tag.
        card: String,
        /// The pins.
        pins: Vec<CardPin>,
    },
    /// The device can be attached to the card, a valve terminal, at `position`, and then bound where it was dropped.
    Attach {
        /// The device.
        device: Uuid,
        /// Its tag.
        tag: String,
        /// The card (the channel's module).
        card: Uuid,
        /// The card's tag.
        card_tag: String,
        /// The first free valve position (1-based).
        position: u32,
    },
    /// Neither: the device is not wired to a channel pin of the card and cannot be attached to it.
    Neither {
        /// The device's tag (empty for a function on no device).
        device: String,
        /// The card's tag.
        card: String,
        /// The card serves valve positions, but none is free (or the device sits on another assembly).
        valve_terminal: bool,
    },
}

/// The channel pins of `module`: the CPs of its own functions whose designation the part's channel → pin map gives
/// for one of its channels (normaliser N3's pins). Empty for a card without the map (a valve terminal's internal
/// channels).
fn channel_pins(q: &Q, module: Id<Device>) -> BTreeSet<(Id<Function>, u16)> {
    let mut out = BTreeSet::new();
    let Some((_, section)) = module_part(q, module) else {
        return out;
    };
    let Some(pin_of) = section.pin_of.as_ref() else {
        return out;
    };
    let names: BTreeSet<String> = (0..section.channel_count())
        .filter_map(|n| channel_pin(pin_of, n))
        .collect();
    for f in q.idx().functions_of_device(module) {
        for cp in q.get::<FunctionCps>(f).iter() {
            if names.contains(&cp.designation) {
                out.insert((f, cp.idx));
            }
        }
    }
    out
}

/// The words of a channel in a sentence: its printed address (`Q0.2`), else `channel <n> of <card>`.
pub(crate) fn channel_words(q: &ew_derive::Q, channel: Uuid) -> Option<String> {
    let ch = q.table::<Channel>().get(Id::from_uuid(channel))?;
    let address = q
        .get::<ChannelAddresses>(ch.module)
        .iter()
        .find(|e| e.channel == ch.id)
        .and_then(|e| match &e.address {
            ChannelAddr::At { text, .. } => Some(text.clone()),
            _ => None,
        });
    Some(address.unwrap_or_else(|| format!("channel {} of {}", ch.number, short_tag(q, ch.module))))
}

impl Session {
    /// The internal coil a channel dropped on a valve's symbol binds (FR-PLC-020): a valve draws no
    /// coil CP, since an internal coil is never drawn (doc 11 §3.1), so a drop on any port of a valve function whose
    /// device declares solenoids reaches its coil. Of the declared solenoids with an internal coil CP: the one whose
    /// coil the channel already binds, else the one the channel's module maps the channel to at the valve's position
    /// (the solenoid-position map), else the first whose coil no channel binds, else the first. `None` for a CP of
    /// any other function, so the drop binds where it lands.
    pub fn valve_coil_target(&self, channel: Uuid, function: Uuid, idx: u16) -> Option<(Uuid, u16)> {
        let q = self.query();
        let fid: Id<Function> = Id::from_uuid(function);
        let f = q.functions().get(fid)?;
        let valve = q
            .fndefs()
            .get(f.def)
            .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Valve);
        let device = f.device?;
        if !valve || !q.get::<FunctionCps>(fid).iter().any(|c| c.idx == idx) {
            return None;
        }
        let parts = q.parts();
        let solenoids: Vec<_> = q.devices().get(device)?.parts.iter().find_map(|u| {
            parts
                .get(u.part.copy)
                .and_then(|c| ew_derive::valve_solenoids(&c.item).map(<[_]>::to_vec))
        })?;
        let coils: Vec<(String, CpRef)> = solenoids
            .iter()
            .filter_map(|s| ew_derive::solenoid_coil(&q, device, s).map(|cp| (s.as_str().to_owned(), cp)))
            .collect();
        let bound = q.get::<ChannelsByCp>(());
        let ch: Id<Channel> = Id::from_uuid(channel);
        let mapped = || {
            let c = q.table::<Channel>().get(ch)?;
            q.get::<ew_derive::SolenoidPositions>(c.module)
                .iter()
                .find(|p| p.valve == Some(device) && p.channel == Some(c.number))
                .and_then(|p| p.coil)
        };
        let chosen = coils
            .iter()
            .find(|(_, cp)| bound.at_cp(cp.function, cp.idx).any(|b| b == ch))
            .map(|(_, cp)| *cp)
            .or_else(mapped)
            .or_else(|| {
                coils
                    .iter()
                    .find(|(_, cp)| bound.at_cp(cp.function, cp.idx).next().is_none())
                    .map(|(_, cp)| *cp)
            })
            .or_else(|| coils.first().map(|(_, cp)| *cp))?;
        Some((chosen.function.as_uuid(), chosen.idx))
    }

    /// What the channel `channel` dropped on CP `idx` of `function` can do when that CP is off the channel's card
    /// (see [`OffCardBind`]); `None` when the function is on the card or one of its children (the plain
    /// `plc.bind_channel` applies), or when a record is missing (the command then answers).
    ///
    /// **Wired** first: the dropped CP's potential, else the potential of any CP of the device's functions, holds
    /// channel pins of the card. A device wired to the card is never attached.
    pub fn off_card_bind(&self, channel: Uuid, function: Uuid, idx: u16) -> Option<OffCardBind> {
        let q = self.query();
        let ch = q.table::<Channel>().get(Id::from_uuid(channel))?;
        let module = ch.module;
        let fid: Id<Function> = Id::from_uuid(function);
        let f = q.functions().get(fid)?;
        let devices = q.devices();
        if ew_commands::commands::is_on_module(f.device, module, |d| devices.get(d).and_then(|x| x.parent)) {
            return None;
        }
        let card_tag = short_tag(&q, module);
        let Some(device) = f.device else {
            return Some(OffCardBind::Neither {
                device: String::new(),
                card: card_tag,
                valve_terminal: false,
            });
        };
        let tag = short_tag(&q, device);
        let pins = channel_pins(&q, module);
        if !pins.is_empty() {
            let partition = q.get::<PotentialPartition>(());
            let wired =
                |cps: &mut dyn Iterator<Item = (Id<Function>, u16)>| -> BTreeSet<(Id<Function>, u16)> {
                    let mut out = BTreeSet::new();
                    for (f, i) in cps {
                        let Some(p) = partition.potential_at(CpRef::new(f, i).key()) else {
                            continue;
                        };
                        out.extend(
                            p.cps
                                .iter()
                                .map(|c| (c.function, c.idx))
                                .filter(|c| pins.contains(c)),
                        );
                    }
                    out
                };
            let mut found = wired(&mut std::iter::once((fid, idx)));
            if found.is_empty() {
                let all: Vec<(Id<Function>, u16)> = q
                    .idx()
                    .functions_of_device(device)
                    .flat_map(|f| {
                        q.get::<FunctionCps>(f)
                            .iter()
                            .map(|c| (f, c.idx))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                found = wired(&mut all.into_iter());
            }
            if !found.is_empty() {
                let mut pins: Vec<CardPin> = found
                    .into_iter()
                    .map(|(f, i)| CardPin {
                        function: f.as_uuid(),
                        idx: i,
                        label: cp_label(&q, CpRef::new(f, i)),
                    })
                    .collect();
                pins.sort_by(|a, b| {
                    crate::output::nav_natural_key(&a.label)
                        .cmp(&crate::output::nav_natural_key(&b.label))
                        .then_with(|| (a.function, a.idx).cmp(&(b.function, b.idx)))
                });
                return Some(OffCardBind::Wired {
                    device: tag,
                    card: card_tag,
                    pins,
                });
            }
        }
        // Not wired: a valve terminal takes a device that sits on no assembly at its first free position.
        let positions = module_part(&q, module).and_then(|(_, s)| s.positions);
        if let Some(map) = positions {
            let on_assembly = devices.get(device).is_some_and(|d| d.parent.is_some());
            let taken: BTreeSet<u32> = devices
                .iter()
                .filter(|(_, d)| d.parent == Some(module))
                .filter_map(|(_, d)| d.position)
                .collect();
            let free = (1..=u32::from(map.count)).find(|p| !taken.contains(p));
            if let (false, Some(position)) = (on_assembly, free) {
                return Some(OffCardBind::Attach {
                    device: device.as_uuid(),
                    tag,
                    card: module.as_uuid(),
                    card_tag,
                    position,
                });
            }
            return Some(OffCardBind::Neither {
                device: tag,
                card: card_tag,
                valve_terminal: true,
            });
        }
        Some(OffCardBind::Neither {
            device: tag,
            card: card_tag,
            valve_terminal: false,
        })
    }

    /// The words of a channel in a sentence: its printed address (`Q0.2`), else `channel <n> of <card>`.
    pub fn channel_words(&self, channel: Uuid) -> Option<String> {
        channel_words(&self.query(), channel)
    }

    /// The module a channel belongs to; `None` for a missing channel.
    pub fn channel_module(&self, channel: Uuid) -> Option<Uuid> {
        let q = self.query();
        let ch = q.table::<Channel>().get(Id::from_uuid(channel))?;
        Some(ch.module.as_uuid())
    }

    /// The channels other than `except` bound to CP `idx` of `function`, in ID order: the ones `plc.bind_channel`
    /// unbinds when it binds `except` there (FR-PLC-005).
    pub fn channels_bound_at(&self, function: Uuid, idx: u16, except: Uuid) -> Vec<Uuid> {
        let q = self.query();
        let index = q.get::<ChannelsByCp>(());
        index
            .at_cp(Id::from_uuid(function), idx)
            .map(|c| c.as_uuid())
            .filter(|c| *c != except)
            .collect()
    }

    /// The label of CP `idx` of `function` (`-101A3:4`; `cp_label`), empty for an unknown function.
    pub fn cp_text(&self, function: Uuid, idx: u16) -> String {
        cp_label(&self.query(), CpRef::new(Id::from_uuid(function), idx))
    }
}
