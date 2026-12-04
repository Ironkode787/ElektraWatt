// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_placements` (doc 07 §3.3, §5.11; doc 12 §3.5; FR-LAY-007): a device's placements follow its part
//! uses, whichever command changed them (`part.assign`, `fields.set` of `parts` from Properties or Parts), so that a
//! part replaced leaves no placement naming the part that left (EW-LAY-003).
//!
//! - **Trigger.** A device of the transaction whose `parts` differ from the base snapshot.
//! - **Effect.** [`crate::commands::layout::follow_device_parts`]: where one copy left and one joined, the placements
//!   that named the one name the other; on a rail a part the rail no longer takes is unplaced, a changed footprint keeps
//!   its edge towards the rail's start, and a wider one pushes the items after it by the cascade of a growing strip.
//!   The changed devices of one rail are laid together, in rail order; a size unknown before or after moves nothing.
//!
//! Idempotent: a changed placement's pose is computed from the base snapshot, the others' from where the transaction
//! holds them, and a placement that follows names the copy the device uses.

use ew_ids::Id;
use ew_schema::{Device, Kind, Part};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `part_placements`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PartPlacements;

impl Normaliser for PartPlacements {
    fn id(&self) -> &'static str {
        "part_placements"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed_devices: Vec<(Id<Device>, Vec<Id<Part>>)> = Vec::new();
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            let Some(before) = tx.base_row(&key).and_then(|r| r.get::<Device>().cloned()) else {
                continue;
            };
            if before.parts == dev.parts {
                continue;
            }
            changed_devices.push((dev.id, before.parts.iter().map(|u| u.part.copy).collect()));
        }
        if changed_devices.is_empty() {
            return Ok(false);
        }
        crate::commands::layout::follow_device_parts(tx, &changed_devices)
    }
}
