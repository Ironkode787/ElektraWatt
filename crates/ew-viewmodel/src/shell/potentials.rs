// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a change of a potential does to its wires, said once wherever the change is made (doc 08 §14.4 rule 9):
//! Properties, the Potentials table, F2 on its row, the card that offers a name, the form What comes in here, and Save
//! in Parts of a part whose pins give or carry something else.
//!
//! Not here: the change itself (`Session::potential_command`); where a potential is picked (`schematic/bond.rs`).

use std::collections::BTreeMap;

use ew_api::output::{Uuid, WireLook};
use serde_json::Value;

use super::Outcome;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::{count_key, key, strings};

impl Frame {
    /// The size and colour of every wire, read before a change of a potential or of a part for
    /// [`Self::wires_changed`].
    pub(in crate::shell) fn wire_looks(&self) -> Vec<WireLook> {
        self.project_session()
            .map(ew_api::Session::wire_looks)
            .unwrap_or_default()
    }

    /// What the change of `potentials` did to the wires, `before` their looks before it: the most frequent change in
    /// words and the count of the others; `None` where no wire changed. Without a potential, a part's change, it names
    /// none. A cable's cores are not counted: their cable says them (`Whole::say_aside`).
    pub(in crate::shell) fn wires_changed(&self, before: &[WireLook], potentials: &[Uuid]) -> Option<String> {
        let mark = strings::LengthOf::project(self.project_session());
        let was: BTreeMap<Uuid, &WireLook> = before.iter().map(|w| (w.wire, w)).collect();
        let now = self.wire_looks();
        let mut changes: BTreeMap<(String, String), usize> = BTreeMap::new();
        for w in now.iter().filter(|w| !w.core) {
            let Some(old) = was.get(&w.wire).filter(|old| **old != w) else {
                continue;
            };
            let said = |look: &WireLook| {
                let mut parts = Vec::new();
                if old.csa != w.csa {
                    parts.push(look.csa.as_deref().map(|csa| strings::mm_number(csa, mark)));
                }
                if old.colour != w.colour {
                    parts.push(look.colour.clone());
                }
                let words = parts.into_iter().map(|p| p.unwrap_or_else(|| "—".to_owned()));
                words.collect::<Vec<_>>().join(" ")
            };
            *changes.entry((said(old), said(w))).or_default() += 1;
        }
        let total: usize = changes.values().sum();
        let ((old, new), n) = changes.into_iter().max_by_key(|(_, n)| *n)?;
        let session = self.project_session()?;
        let mut names: Vec<String> = potentials
            .iter()
            .filter_map(|p| session.potential_name(*p))
            .collect();
        names.dedup();
        let mut said = if potentials.is_empty() {
            strings::format_counted(count_key!("toast-part-wires"), n, &[&old, &new])
        } else {
            strings::format_counted(
                count_key!("toast-potential-wires"),
                n,
                &[&names.join(", "), &old, &new],
            )
        };
        if total > n {
            said.push(' ');
            said.push_str(&strings::format_count(
                count_key!("toast-potential-wires-more"),
                total - n,
            ));
        }
        Some(said)
    }
}

impl Whole {
    /// Gives the potential `potential` the values `values` (`Session::potential_values`) in one undo step, and says
    /// what it did to the wires.
    pub(super) fn commit_potential(&mut self, potential: Uuid, values: &[(String, Value)]) -> Outcome {
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let command = match session.potential_command(potential, values) {
            Ok(command) => command,
            Err(reason) => return Outcome::Refused { reason },
        };
        let before = self.wire_looks();
        let out = self.commit_from_host(&command);
        self.tools.looks_before = None;
        if out == Outcome::Done
            && let Some(said) = self.wires_changed(&before, &[potential])
        {
            self.notify(said, true);
        }
        out
    }
}
