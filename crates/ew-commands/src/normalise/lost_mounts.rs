// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `lost_mounts` (doc 06 §3.2 row 3b, doc 11 §3.4 rule 14): a sensor that loses its mount and stays keeps the
//! place it stood in.
//!
//! - **Trigger.** A `senses` link of the base that the transaction removes or changes (its actuator deleted, the link
//!   deleted, its kind set), whose sensor is still there and mounted nowhere.
//! - **Effect.** The structure the sensor took from its actuator before the transaction becomes its own slots, stored
//!   where it differs from what its page gives ([`ew_derive::structure_without_mount`]).
//!
//! It runs before online numbering, which counts in the structure a tag stands in. Idempotent: a second run finds the
//! same slots stored.

use std::collections::BTreeSet;

use ew_derive::{Q, StructureOf};
use ew_ids::Id;
use ew_model::AnyRow;
use ew_schema::{Device, DeviceLinkKind, Kind};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `lost_mounts`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LostMounts;

impl Normaliser for LostMounts {
    fn id(&self) -> &'static str {
        "lost_mounts"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let sensors: BTreeSet<Id<Device>> = tx
            .changed_of(Kind::DeviceLink)
            .iter()
            .filter_map(|k| match tx.base_row(k) {
                Some(AnyRow::DeviceLink(l)) if l.kind == DeviceLinkKind::Senses => Some(l.from),
                _ => None,
            })
            .filter(|s| tx.exists::<Device>(*s) && !crate::commands::sensor::is_mounted(tx, *s))
            .collect();
        if sensors.is_empty() {
            return Ok(false);
        }
        let model = tx.planning_model()?.clone();
        let (before, now) = (Q::new(tx.base_model()), Q::new(&model));
        let mut changed = false;
        for sensor in sensors {
            let mut stood = before.get::<StructureOf>(sensor).as_ref().clone();
            // A structure node the transaction removes is no place any more.
            stood.slots.retain(|_, s| now.structure_nodes().contains(s.node));
            let own = ew_derive::structure_without_mount(&now, sensor, &stood);
            if tx.require::<Device>(sensor)?.structure != own {
                tx.update::<Device>(sensor, |d| d.structure = own)?;
                changed = true;
            }
        }
        Ok(changed)
    }
}
