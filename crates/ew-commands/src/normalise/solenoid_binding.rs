// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser #13, solenoid binding (N2 = N-FL-3; doc 06 §3.2 row 13, doc 10 §3.3, doc 11 §4.2;
//! FR-PLC-051).
//!
//! A module whose part carries a solenoid-position map (`PlcSection.positions`, doc 10 §2.6) binds the coil
//! of each solenoid that a valve child declares to the channel the map assigns:
//!
//! - **Pairs.** Each entry of `ew_derive::SolenoidPositions` over the transaction's state, so the derivation's
//!   step 4 and this normaliser agree: per valve position and map entry, the valve that holds the position, the
//!   channel number the map assigns (below the part's channel count) and the valve's coil CP
//!   (`ew_derive::solenoid_coil`).
//! - **Trigger.** A pair is considered when its valve is new in the transaction, moved (parent or position
//!   changed), changed its parts, or gained a function; or when the pair's channel is new in the
//!   transaction (N1 created the module's channels after the valves existed).
//!   Pairs of untouched valves and old channels are never reconsidered, so an explicit unbinding stays
//!   (accepted as a deviation from FR-PLC-051, which the design pass rewords; a
//!   moved valve whose coil stays bound elsewhere gets a notice).
//! - **Effect.** The channel takes `binding = Cp(coil)` when the channel is unbound and no channel binds the
//!   coil. An explicit binding wins: a coil that a channel already binds is left as it is (FR-PLC-051), and a
//!   channel bound to something else keeps its binding while the coil stays unbound, with a notice (EW-FL-002
//!   reports the unbound solenoid). A map entry that does not resolve at the position is noticed for a
//!   triggered valve. Ties break by ID; the modules run in ID order.
//! - **Leaving the module.** Before the pairs,
//!   every device of the transaction whose parent changed (by `assembly.attach`, a paste or any other path) is
//!   checked: each channel bound to a CP of one of its functions whose module it is no longer on
//!   (`commands::is_on_module`: the module itself or one of its descendants) is unbound in the same transaction, with
//!   the notice "channel N of M is unbound because D is no longer in the module" (N the channel number, M the module, D the device). A
//!   move within the module keeps the binding. The check scans the device's bound channels, not its old module,
//!   because the pairs are keyed by the new parent. The descendants of a moved device (a sub-assembly) are checked
//!   alike, through the parent index: "channel N of M is unbound because V was removed from the module with D" (V the descendant,
//!   D the moved device).
//! - **Children**: a module's children are recorded as read (`commands::assembly::views_of`), not the device
//!   table, so a prepared transaction re-runs when a child is added meanwhile.
//! - **Notices** name records in words (`crate::words`), never by ID.
//!
//! Idempotent: a second run finds each coil bound and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_schema::{Channel, Device, Endpoint, Function, Kind};

use crate::commands::assembly::views_of;
use crate::commands::is_on_module;
use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::normalise::channel_instantiation::{binding_words, channels_by_number, module_section};
use crate::tx::TxBuilder;
use crate::words;

/// Normaliser #13.
#[derive(Clone, Copy, Debug, Default)]
pub struct SolenoidBinding;

/// Whether a valve device was added, moved or re-parted in this transaction.
fn valve_changed(tx: &TxBuilder<'_>, dev: &Device) -> bool {
    match tx
        .base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().cloned())
    {
        None => true,
        Some(b) => b.parent != dev.parent || b.position != dev.position || b.parts != dev.parts,
    }
}

/// Whether a device of the transaction is new or has another parent than in the base snapshot.
fn parent_changed(tx: &TxBuilder<'_>, dev: &Device) -> bool {
    tx.base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().cloned())
        .is_none_or(|b| b.parent != dev.parent)
}

/// Unbinds every channel bound to a CP of a function of `moved` or of one of its descendants whose module
/// that device is no longer on, with a notice each. Returns whether it unbound one.
fn unbind_departed(tx: &mut TxBuilder<'_>, moved: &Device) -> Result<bool, CmdError> {
    let mut changed = false;
    for device in subtree(tx, moved.id) {
        changed |= unbind_device(tx, device, moved.id)?;
    }
    Ok(changed)
}

/// `root` and its descendants, through the parent index, `root` first and then breadth first in ID order;
/// a cycle (EW-INV-009) is visited once.
fn subtree(tx: &TxBuilder<'_>, root: Id<Device>) -> Vec<Id<Device>> {
    let mut seen = BTreeSet::from([root]);
    let mut out = vec![root];
    let mut at = 0;
    while let Some(&d) = out.get(at) {
        at += 1;
        for c in tx.children_of(d) {
            if seen.insert(c) {
                out.push(c);
            }
        }
    }
    out
}

/// Unbinds the channels bound to `device`'s functions whose module it is no longer on; `moved` is the device whose
/// parent changed (`device` itself or an ancestor).
fn unbind_device(tx: &mut TxBuilder<'_>, device: Id<Device>, moved: Id<Device>) -> Result<bool, CmdError> {
    let Some(device) = tx.get::<Device>(device) else {
        return Ok(false);
    };
    let mut functions = tx.functions_of_device(device.id);
    functions.sort();
    let mut bound: BTreeSet<Id<Channel>> = BTreeSet::new();
    for f in functions {
        let Some(func) = tx.get::<Function>(f) else {
            continue;
        };
        for idx in crate::commands::common::function_cp_indices(tx, &func, &device) {
            bound.extend(tx.channels_at_cp(f, idx));
        }
    }
    let mut changed = false;
    for id in bound {
        let Some(c) = tx.get::<Channel>(id) else {
            continue;
        };
        let on = is_on_module(Some(device.id), c.module, |d| {
            tx.get::<Device>(d).and_then(|x| x.parent)
        });
        if on {
            continue;
        }
        tx.update::<Channel>(id, |c| c.binding = None)?;
        let (number, module, left) = (c.number.to_string(), c.module, device.id);
        tx.notice_named(move |tx| {
            let (m, l) = (words::device(tx, module), words::device(tx, left));
            Some(if moved == left {
                text!("notice-solenoid-left", number.clone(), m, l)
            } else {
                text!(
                    "notice-solenoid-left-with",
                    number.clone(),
                    m,
                    l,
                    words::device(tx, moved)
                )
            })
        });
        changed = true;
    }
    Ok(changed)
}

impl Normaliser for SolenoidBinding {
    fn id(&self) -> &'static str {
        "solenoid_binding"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed = false;
        // A device that left its module releases the channels bound to it, before the pairs bind again
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            if parent_changed(tx, &dev) {
                changed |= unbind_departed(tx, &dev)?;
            }
        }
        // the triggered valves by module, and the new channel numbers by module
        let mut valves: BTreeMap<Id<Device>, BTreeSet<Id<Device>>> = BTreeMap::new();
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            match dev.parent {
                Some(module) if valve_changed(tx, &dev) => {
                    valves.entry(module).or_default().insert(dev.id);
                }
                _ => {}
            }
        }
        for key in tx.changed_of(Kind::Function) {
            if !tx.is_new(&key) {
                continue;
            }
            let Some(f) = tx.get::<Function>(key.1.cast()) else {
                continue;
            };
            let Some(valve) = f.device else { continue };
            if let Some(module) = tx.get::<Device>(valve).and_then(|d| d.parent) {
                valves.entry(module).or_default().insert(valve);
            }
        }
        let mut fresh: BTreeMap<Id<Device>, BTreeSet<u16>> = BTreeMap::new();
        for key in tx.changed_of(Kind::Channel) {
            if !tx.is_new(&key) {
                continue;
            }
            if let Some(c) = tx.get::<Channel>(key.1.cast()) {
                fresh.entry(c.module).or_default().insert(c.number);
            }
        }
        let modules: BTreeSet<Id<Device>> = valves.keys().chain(fresh.keys()).copied().collect();
        for module in modules {
            let Some(dev) = tx.get::<Device>(module) else {
                continue;
            };
            let Some(section) = module_section(tx, &dev) else {
                continue;
            };
            let count = section.channel_count();
            if section.positions.is_none() {
                continue;
            }
            let triggered = valves.remove(&module).unwrap_or_default();
            let new_numbers = fresh.remove(&module).unwrap_or_default();
            let channels = channels_by_number(tx, module);
            let slots = views_of(tx, module)?.get::<ew_derive::SolenoidPositions>(module);
            for slot in slots.iter() {
                // without a valve, or one that does not declare this solenoid, there is nothing to bind
                let (Some(valve), Some(coil)) = (slot.valve, slot.coil) else {
                    continue;
                };
                let coil = (coil.function, coil.idx);
                let position = slot.position;
                let valve_triggered = triggered.contains(&valve);
                let Some(number) = slot.channel else {
                    if valve_triggered {
                        let solenoid = slot.solenoid.to_string();
                        tx.notice_named(move |tx| {
                            Some(text!(
                                "notice-solenoid-no-channel",
                                solenoid.clone(),
                                words::device(tx, valve),
                                words::device(tx, module),
                                count.to_string(),
                                position.to_string()
                            ))
                        });
                    }
                    continue;
                };
                if !valve_triggered && !new_numbers.contains(&number) {
                    continue;
                }
                let Some(channel) = channels.get(&number) else {
                    continue; // not instantiated: N1 creates it, and this pair runs again then
                };
                // whether some channel binds the coil: an index lookup with read-your-writes
                if !tx.channels_at_cp(coil.0, coil.1).is_empty() {
                    // An explicit or earlier binding of the coil wins, also
                    // after a move; a move rebinds only coils without a binding, and an explicit rebind
                    // is `plc.bind_channel` (the design pass rewords FR-PLC-051 and doc 10 §3.3). A
                    // triggered valve whose coil stays on another channel than the map's says so.
                    let on_map = tx
                        .get::<Channel>(channel.id)
                        .is_some_and(|c| c.binding == Some(Endpoint::Cp(coil.0, coil.1)));
                    if valve_triggered && !on_map {
                        let solenoid = slot.solenoid.to_string();
                        tx.notice_named(move |tx| {
                            Some(text!(
                                "notice-solenoid-stays",
                                solenoid.clone(),
                                words::device(tx, valve),
                                words::device(tx, module),
                                number.to_string(),
                                position.to_string()
                            ))
                        });
                    }
                    continue;
                }
                let current = tx.get::<Channel>(channel.id).and_then(|c| c.binding.clone());
                if current.is_some() {
                    let solenoid = slot.solenoid.to_string();
                    tx.notice_named(move |tx| {
                        Some(text!(
                            "notice-solenoid-channel-taken",
                            solenoid.clone(),
                            words::device(tx, valve),
                            number.to_string(),
                            words::device(tx, module),
                            binding_words(tx, current.as_ref())
                        ))
                    });
                    continue;
                }
                tx.update::<Channel>(channel.id, |c| c.binding = Some(Endpoint::Cp(coil.0, coil.1)))?;
                changed = true;
            }
        }
        Ok(changed)
    }
}
