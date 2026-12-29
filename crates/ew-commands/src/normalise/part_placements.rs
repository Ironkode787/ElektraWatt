// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_placements` (doc 07 §3.3, §5.11; doc 12 §3.5; FR-LAY-007): a device's placements follow its part
//! uses, whichever command changed them (`part.assign`, `fields.set` of `parts` from Properties or Parts), so that a
//! part replaced or removed leaves no placement naming the part that left (EW-LAY-003) or standing for another use.
//!
//! - **Trigger.** A device of the transaction whose `parts` differ from the base snapshot; a part copy the transaction
//!   changed in place (`part.edit_copy`, `library.update`), for every device that uses it; a strip whose own
//!   accessories or accessory choices differ (an accessory added, moved, taken off, its part replaced or left off).
//! - **Effect.** [`crate::commands::layout::follow_device_parts`]: each placement follows the part use it realised,
//!   naming the part now in its place, and goes with it, with a notice, where the use left (the own part's placement
//!   stays without a part: it is the device's place); on a rail a part the rail no longer takes is unplaced, a changed
//!   footprint keeps its edge towards the rail's start, and a wider one pushes the items after it by the cascade of a growing strip.
//!   The changed devices of one rail are laid together, in rail order; a size unknown before or after moves nothing.
//!   On a surface (a plate or a door), a placement moves its stored point so that its footprint's middle stays (a strip
//!   keeps its stored start).
//!   A strip whose terminal's part or whose accessories changed and widened it pushes as a growing strip does
//!   ([`crate::commands::layout::push_after_growth`]).
//!
//! Idempotent: a changed placement's pose is computed from the base snapshot, the others' from where the transaction
//! holds them, and a placement that follows names the copy the device uses.

use std::collections::BTreeSet;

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
        let mut changed_devices: Vec<Id<Device>> = Vec::new();
        // A strip given, moved or choosing an accessory (the strip editor's Add accessory, a Part cell, Leave off) is
        // as long as what it carries: it pushes as a growing strip does.
        let mut strips: BTreeSet<Id<Device>> = BTreeSet::new();
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            let Some(before) = tx.base_row(&key).and_then(|r| r.get::<Device>().cloned()) else {
                continue;
            };
            let carried = |d: &Device| d.aspects.strip.as_ref().map(|s| s.accessories.clone());
            if dev.aspects.strip.is_some()
                && (before.accessory_choices != dev.accessory_choices || carried(&before) != carried(&dev))
            {
                strips.insert(dev.id);
            }
            if before.parts == dev.parts {
                continue;
            }
            changed_devices.push(dev.id);
        }
        // A part copy changed in place (Save of the project's copy, Update from the library): the devices that use it
        // follow as a replaced part's do. A strip whose terminal's part changed pushes as a growing strip does.
        let copies: Vec<Id<Part>> = (tx.changed_of(Kind::Part).into_iter())
            .filter(|key| tx.base_row(key).is_some())
            .map(|key| key.1.cast())
            .collect();
        if !copies.is_empty() {
            let model = tx.planning_model()?.clone();
            let q = ew_derive::Q::new(&model);
            for (id, d) in q.devices().iter() {
                if d.parts.iter().any(|u| copies.contains(&u.part.copy)) && !changed_devices.contains(&id) {
                    changed_devices.push(id);
                }
            }
        }
        if changed_devices.is_empty() && strips.is_empty() {
            return Ok(false);
        }
        strips.extend(
            (changed_devices.iter())
                .filter_map(|d| Some(tx.get::<Device>(*d)?.aspects.terminal.as_ref()?.strip)),
        );
        let mut changed = !changed_devices.is_empty()
            && crate::commands::layout::follow_device_parts(tx, &changed_devices)?;
        for strip in strips {
            changed |= crate::commands::layout::push_after_growth(tx, strip)?;
        }
        Ok(changed)
    }
}
