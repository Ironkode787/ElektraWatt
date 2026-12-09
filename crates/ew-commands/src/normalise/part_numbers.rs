// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_numbers` (doc 12 §2.3, EW-INV-027): a part use is told apart by its part and its added-part number,
//! so the second use of a part copy that a device uses without a number takes a number, whichever command made it
//! (`fields.set` of `parts`, the QET and EPLAN imports through `import.apply`). A table import's new project takes the same rule as it is read ([`super::steps_on_open`]), and so do the devices a
//! paste or a macro's insert brings in, before the invariants judge them ([`numbered_uses`] with a number given twice
//! as well); `part.assign` refuses a replacement that would give a device a part as its own twice.
//!
//! - **Trigger.** A device of the transaction, new or changed.
//! - **Effect.** [`numbered_uses`]: each use without a number whose copy an earlier use without a number holds takes
//!   the lowest number no use of the device carries, in the order of the uses. A number a caller gives twice stays:
//!   EW-INV-027 refuses it in words.
//!
//! Idempotent: after it no two uses without a number of one device share a copy.

use std::collections::BTreeSet;

use ew_schema::{Device, Kind, PartUse};

use crate::commands::added_part::free_number;
use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `part_numbers`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PartNumbers;

impl Normaliser for PartNumbers {
    fn id(&self) -> &'static str {
        "part_numbers"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed = false;
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            if let Some(parts) = numbered_uses(&dev, false) {
                tx.update::<Device>(dev.id, |d| d.parts = parts)?;
                changed = true;
            }
        }
        Ok(changed)
    }
}

/// The part uses of `device` with each use without a number whose copy an earlier use without a number holds given the
/// lowest number no use carries, in the order of the uses (doc 12 §2.3); with `twice` (a file read, the step on open),
/// each use whose number an earlier use carries as well. `None` where every use is told apart already.
pub(crate) fn numbered_uses(device: &Device, twice: bool) -> Option<Vec<PartUse>> {
    let mut d = device.clone();
    let mut own = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    let mut changed = false;
    for i in 0..d.parts.len() {
        let apart = match d.parts[i].added {
            None => own.insert(d.parts[i].part.copy),
            Some(n) => numbers.insert(n) || !twice,
        };
        if !apart {
            let n = free_number(&d);
            d.parts[i].added = Some(n);
            numbers.insert(n);
            changed = true;
        }
    }
    changed.then_some(d.parts)
}
