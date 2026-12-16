// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-4 `drives_link` (doc 06 §3.2 row 16, doc 11 §4.2, FR-FLU-029): the first line from a
//! valve's working port to an actuator links the valve to the device it drives.
//!
//! - **Trigger.** A `fluid` connection new in the transaction.
//! - **The net.** The fluid net of that line in the transaction's state: the CPs reached through `fluid` connections, their
//!   junctions and the `short` internal links of the functions on it (a bulkhead fitting in the cabinet's wall). A CP's port role is its FnDef CP's (the CP of the same index, the rule of `function_cps`).
//! - **Effect.** For each valve with a working port (`working2`, `working4`) of a function on a FnDef of contact kind
//!   `valve` in the net, and no `drives` link of its own: when the net holds a `consumer` port of exactly one device
//!   outside the valve and its parent chain, it adds `DeviceLink {from: valve, to: that device, kind: drives}` with the
//!   ID `v5(valve, "drives" ␟ device)`, with the notice `<valve> now drives <device>`; with two or more such devices it
//!   adds no link and says so. An existing link is the user's and stays.
//!
//! Idempotent: the valve has its link after the first run. Reads records only (the transaction-read rule).

use std::collections::BTreeSet;

use ew_ids::{Id, v5};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, ContactKind, Device, DeviceLink, DeviceLinkKind, Extra, FluidPortRole, FnDef,
    Function, InternalKind, Kind, LibCopy,
};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;
use crate::words;

/// Normaliser N-FL-4.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrivesLink;

/// The CPs of the fluid net of `line` in the transaction: breadth first through `fluid` connections and junctions, and
/// through the `short` internal links of the functions it reaches (an in-line fitting: the bulkhead a tube leaves the
/// cabinet by).
fn net_cps(tx: &TxBuilder<'_>, line: &Connection) -> BTreeSet<(Id<Function>, u16)> {
    let mut seen: BTreeSet<EndpointKey> = BTreeSet::new();
    let mut queue: Vec<EndpointKey> = [&line.a, &line.b]
        .into_iter()
        .filter_map(EndpointKey::of)
        .collect();
    while let Some(node) = queue.pop() {
        if !seen.insert(node) {
            continue;
        }
        if let EndpointKey::Cp(f, idx) = node {
            let def = tx
                .get::<Function>(f)
                .and_then(|function| tx.get::<LibCopy<FnDef>>(function.def));
            for link in def.iter().flat_map(|d| d.item.internal.iter()) {
                if link.kind == InternalKind::Short && (link.a == idx || link.b == idx) {
                    let other = if link.a == idx { link.b } else { link.a };
                    queue.push(EndpointKey::Cp(f, other));
                }
            }
        }
        for c in tx.connections_at(node) {
            let Some(c) = tx.get::<Connection>(c) else {
                continue;
            };
            if !matches!(c.kind, ConnectionKind::Fluid(_)) {
                continue;
            }
            queue.extend([&c.a, &c.b].into_iter().filter_map(EndpointKey::of));
        }
    }
    seen.into_iter()
        .filter_map(|k| match k {
            EndpointKey::Cp(f, idx) => Some((f, idx)),
            EndpointKey::Junction(_) => None,
        })
        .collect()
}

/// The port role of CP `idx` of a function and whether the function is a valve (its FnDef's contact kind).
fn role_of(tx: &TxBuilder<'_>, f: Id<Function>, idx: u16) -> Option<(Id<Device>, FluidPortRole, bool)> {
    let function = tx.get::<Function>(f)?;
    let device = function.device?;
    let def = tx.get::<LibCopy<FnDef>>(function.def)?;
    let role = def.item.cps.iter().find(|c| c.idx == idx)?.port_role.clone()?;
    Some((device, role, def.item.contact_kind == ContactKind::Valve))
}

/// The device and its parent chain in the transaction.
fn chain(tx: &TxBuilder<'_>, device: Id<Device>) -> Vec<Id<Device>> {
    let mut out = vec![device];
    let mut at = device;
    while let Some(p) = tx.get::<Device>(at).and_then(|d| d.parent) {
        if out.contains(&p) {
            break;
        }
        out.push(p);
        at = p;
    }
    out
}

/// Devices in words: "-A", "-A and -B", "-A, -B and -C".
fn listed(tx: &TxBuilder<'_>, devices: &[Id<Device>]) -> ew_l10n::TextArg {
    words::and_list(devices.iter().map(|d| words::device(tx, *d)).collect())
}

impl Normaliser for DrivesLink {
    fn id(&self) -> &'static str {
        "drives_link"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let lines: Vec<Connection> = tx
            .changed_of(Kind::Connection)
            .into_iter()
            .filter(|k| tx.is_new(k))
            .filter_map(|k| tx.get::<Connection>(k.1.cast()))
            .filter(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
            .map(|c| (*c).clone())
            .collect();
        let mut changed = false;
        for line in lines {
            let mut valves: BTreeSet<Id<Device>> = BTreeSet::new();
            let mut consumers: BTreeSet<Id<Device>> = BTreeSet::new();
            for (f, idx) in net_cps(tx, &line) {
                match role_of(tx, f, idx) {
                    Some((d, FluidPortRole::Working2 | FluidPortRole::Working4, true)) => {
                        valves.insert(d);
                    }
                    Some((d, FluidPortRole::Consumer, _)) => {
                        consumers.insert(d);
                    }
                    _ => {}
                }
            }
            for valve in valves {
                let linked = tx
                    .iter::<DeviceLink>()
                    .into_iter()
                    .any(|l| l.from == valve && l.kind == DeviceLinkKind::Drives);
                if linked {
                    continue;
                }
                let held = chain(tx, valve);
                let driven: Vec<Id<Device>> =
                    consumers.iter().copied().filter(|d| !held.contains(d)).collect();
                match driven.as_slice() {
                    [] => {}
                    [device] => {
                        tx.insert(DeviceLink {
                            id: Id::from_uuid(v5::drives_link_id(valve.as_uuid(), device.as_uuid())),
                            v: 1,
                            from: valve,
                            to: *device,
                            kind: DeviceLinkKind::Drives,
                            at: None,
                            source_ref: None,
                            extra: Extra::new(),
                        })?;
                        let device = *device;
                        tx.notice_named(move |tx| {
                            Some(text!(
                                "notice-drives-now",
                                words::device(tx, valve),
                                words::device(tx, device)
                            ))
                        });
                        changed = true;
                    }
                    several => {
                        let several = several.to_vec();
                        tx.notice_named(move |tx| {
                            Some(text!(
                                "notice-drives-several",
                                words::device(tx, valve),
                                listed(tx, &several)
                            ))
                        });
                    }
                }
            }
        }
        Ok(changed)
    }
}
