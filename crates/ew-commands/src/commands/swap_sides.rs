// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal.swap_sides` (`SwapTerminalSides`, doc 08 §6.3): the lever by hand for the side a wire lands on.

use std::collections::BTreeSet;

use ew_derive::{FunctionCps, Q};
use ew_ids::Id;
use ew_schema::{Device, Function, KeyedList, PinMapEntry, Representation, Side};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::geometry::rep_cps;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// `terminal.swap_sides` (`SwapTerminalSides`): each terminal's side 1 and side 2 change places (doc 08 §6.3). Everything
/// at a side-1 clamp, its wires and a bond or a potential's definition there, moves to the side-2 clamp of the same level
/// (the n-th side-1 clamp of a level in CP order to the n-th side-2 clamp of that level) and back, and each representation that draws the terminal alone draws
/// each clamp at its partner's pin (its pin map): nothing on the page moves, not the symbol nor its texts, and the
/// letters at the pins follow the wires. A terminal of several levels swaps every level at once, whichever of its
/// symbols is chosen. Refused in words: a device that is no terminal, a terminal without a clamp on each side, one
/// drawn in a strip segment. One undo step. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwapTerminalSides {
    /// The terminal devices, at least one.
    #[schemars(with = "Vec<UuidS>")]
    pub terminals: Vec<Id<Device>>,
}

/// Draws each clamp of `f` in `rep` at the pin of its partner (`other`), so that a wire moved to the partner stays at
/// the pin it is drawn at; a pin of another function keeps its entry. Each symbol of a block draws its own level.
pub(super) fn draw_partners(
    tx: &mut TxBuilder<'_>,
    rep: &Representation,
    f: Id<Function>,
    other: &dyn Fn(u16) -> Option<u16>,
) -> Result<(), CmdError> {
    let entries: Vec<PinMapEntry> = rep_cps(tx, rep)
        .iter()
        .map(|c| PinMapEntry {
            symbol_cp: c.symbol_cp,
            function: c.function,
            idx: if c.function == f {
                other(c.idx).unwrap_or(c.idx)
            } else {
                c.idx
            },
            extra: Default::default(),
        })
        .collect();
    let pin_map = KeyedList::from_vec(entries)
        .map_err(|e| CmdError::internal(format!("the pin map of a terminal: {e}")))?;
    tx.update::<Representation>(rep.id, |rep| rep.pin_map = pin_map)
}

impl Command for SwapTerminalSides {
    const NAME: &'static str = "terminal.swap_sides";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.terminals.is_empty() {
            return tx.reject(text!("refusal-swap-sides-none"));
        }
        let model = tx.base_model();
        let q = Q::new(model);
        for t in &self.terminals {
            let device = tx.require::<Device>(*t)?;
            let name = crate::words::device(tx, *t);
            if device.aspects.terminal.is_none() {
                return tx.reject(text!("refusal-swap-sides-not-terminal", name));
            }
            for f in tx.functions_of_device(*t) {
                let cps = q.get::<FunctionCps>(f);
                // The pairs of each level: a block of several levels swaps them all, each wire staying on its level.
                let levels: BTreeSet<Option<u8>> =
                    cps.iter().filter(|c| c.side.is_some()).map(|c| c.level).collect();
                let mut pairs: Vec<(u16, u16)> = Vec::new();
                for level in levels {
                    let side = |s: Side| -> Vec<u16> {
                        let mut v: Vec<u16> = cps
                            .iter()
                            .filter(|c| c.level == level && c.side == Some(s.clone()))
                            .map(|c| c.idx)
                            .collect();
                        v.sort_unstable();
                        v
                    };
                    let (one, two) = (side(Side::Side1), side(Side::Side2));
                    if one.len() != two.len() {
                        return tx.reject(text!("refusal-swap-sides-no-pair", name));
                    }
                    pairs.extend(one.into_iter().zip(two));
                }
                if pairs.is_empty() {
                    return tx.reject(text!("refusal-swap-sides-no-pair", name));
                }
                let other = |i: u16| {
                    pairs
                        .iter()
                        .find_map(|(a, b)| (*a == i).then_some(*b).or_else(|| (*b == i).then_some(*a)))
                };
                // The representations first: each must be one that can turn.
                for r in tx.reps_of_function(f) {
                    let rep = tx.require::<Representation>(r)?;
                    if rep.functions.len() != 1 {
                        return tx.reject(text!("refusal-swap-sides-segment", name));
                    }
                    draw_partners(tx, &rep, f, &other)?;
                }
                // Then everything at a clamp of a pair moves to the other clamp: the wires, and with them what says
                // what they are, a bond or a potential's definition at the clamp.
                tx.move_cps(&BTreeSet::from([f]), &BTreeSet::new(), &|f, i| {
                    (f, other(i).unwrap_or(i))
                })?;
            }
        }
        Ok(Outcome::default())
    }
}
