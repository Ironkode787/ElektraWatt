// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal.swap_sides` (`SwapTerminalSides`, doc 08 §6.3): the lever by hand for the side a wire lands on.

use ew_derive::{FunctionCps, Q};
use ew_ids::Id;
use ew_schema::{Connection, Device, Endpoint, KeyedList, PinMapEntry, Representation, Side};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::geometry::rep_cps;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// `terminal.swap_sides` (`SwapTerminalSides`): each terminal's side 1 and side 2 change places (doc 08 §6.3). Every
/// connection end on a side-1 clamp moves to the side-2 clamp of the same level (the n-th side-1 clamp in CP order to
/// the n-th side-2 clamp) and back, and each representation that draws the terminal alone draws each clamp at its
/// partner's pin (its pin map): nothing on the page moves, not the symbol nor its texts, and the letters at the pins
/// follow the wires. Refused in words: a device that is no terminal, a terminal without a clamp on each side, one
/// drawn in a strip segment or by a symbol that does not draw both clamps of a pair. One undo step. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwapTerminalSides {
    /// The terminal devices, at least one.
    #[schemars(with = "Vec<UuidS>")]
    pub terminals: Vec<Id<Device>>,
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
                let side = |s: Side| -> Vec<u16> {
                    let mut v: Vec<u16> = cps
                        .iter()
                        .filter(|c| c.side == Some(s.clone()))
                        .map(|c| c.idx)
                        .collect();
                    v.sort_unstable();
                    v
                };
                let (one, two) = (side(Side::Side1), side(Side::Side2));
                if one.is_empty() || one.len() != two.len() {
                    return tx.reject(text!("refusal-swap-sides-no-pair", name));
                }
                let pairs: Vec<(u16, u16)> = one.into_iter().zip(two).collect();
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
                    // Each pin draws the partner of the clamp it drew; a pin of another function keeps its entry.
                    let drawn = rep_cps(tx, &rep);
                    let pairs_drawn = |i: u16| drawn.iter().any(|c| c.function == f && c.idx == i);
                    if pairs.iter().any(|(a, b)| !pairs_drawn(*a) || !pairs_drawn(*b)) {
                        return tx.reject(text!("refusal-swap-sides-not-opposite", name));
                    }
                    let entries: Vec<PinMapEntry> = drawn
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
                        .map_err(|e| CmdError::internal(format!("terminal.swap_sides: the pin map: {e}")))?;
                    tx.update::<Representation>(r, |rep| rep.pin_map = pin_map)?;
                }
                // Then every connection end on a clamp of a pair moves to the other clamp.
                for c in tx.connections_of_function(f) {
                    tx.update::<Connection>(c, |conn| {
                        for e in [&mut conn.a, &mut conn.b] {
                            if let Endpoint::Cp(g, i) = e
                                && *g == f
                                && let Some(j) = other(*i)
                            {
                                *i = j;
                            }
                        }
                    })?;
                }
            }
        }
        Ok(Outcome::default())
    }
}
