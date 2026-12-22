// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-8 `port_opening` (doc 11 §8.4 rule 11): a tube opens the closed port it starts or ends at.
//!
//! A port and a tube are never both stored: a fluid line of the transaction takes the closure (`CpOverride.closure`)
//! off each port it joins, whichever command drew it, moved its end there or pasted it, and a notice says so. A port of
//! an older project that holds both keeps them until its line is touched; it counts as open.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_schema::{ClosureKind, Connection, ConnectionKind, Device, Endpoint, Function, Kind};

use crate::command::Command as _;
use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser N-FL-8.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortOpening;

impl Normaliser for PortOpening {
    fn id(&self) -> &'static str {
        "port_opening"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let ends: BTreeSet<(Id<Function>, u16)> = (tx.changed_of(Kind::Connection).into_iter())
            .filter_map(|k| tx.get::<Connection>(k.1.cast()))
            .filter(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
            .flat_map(|c| [c.a.clone(), c.b.clone()])
            .filter_map(|e| match e {
                Endpoint::Cp(f, idx) => Some((f, idx)),
                _ => None,
            })
            .collect();
        let mut changed = false;
        // Per device and what closed them, the ports opened: one sentence each.
        let mut opened: BTreeMap<(Id<Device>, bool), Vec<String>> = BTreeMap::new();
        for (f, idx) in ends {
            let Some(func) = tx.get::<Function>(f) else {
                continue;
            };
            let Some(silencer) = (func.cp_overrides.get(&idx))
                .and_then(|o| o.closure.as_ref())
                .map(|c| c.kind == ClosureKind::Silencer)
            else {
                continue;
            };
            crate::commands::ClosePort {
                function: f,
                idx,
                closure: None,
                copies: Vec::new(),
            }
            .run(tx)?;
            if let Some(device) = func.device {
                let port = crate::words::cp_designation(tx, f, idx);
                opened.entry((device, silencer)).or_default().push(port);
            }
            changed = true;
        }
        for ((device, silencer), mut ports) in opened {
            ports.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
            tx.notice_naming(device, move |name| {
                let one = ports.len() == 1;
                let ports: Vec<TextArg> = ports.iter().cloned().map(TextArg::Plain).collect();
                let ports = List::new(ports, Text::bare(", "), text!("ports-and"));
                match (silencer, one) {
                    (true, true) => text!("notice-port-opened-silencer", ports, name),
                    (true, false) => text!("notice-ports-opened-silencer", ports, name),
                    (false, true) => text!("notice-port-opened-plug", ports, name),
                    (false, false) => text!("notice-ports-opened-plug", ports, name),
                }
            });
        }
        Ok(changed)
    }
}
