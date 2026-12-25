// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-POT-025 (doc 08 §4.2): the wires from a supply to the first protective device, where nothing the project knows
//! protects them.

use super::*;
use crate::rules::system::{counted, named, one_or_many};

/// How many wires the finding names; the rest are counted.
const SHOWN_WIRES: usize = 6;

/// A wire's name with the wire.
type NamedWire = (String, Id<Connection>);

/// EW-POT-025 "Wires before the first protection" (doc 08 §4.2): safety, o r, warning, project.
pub const UNPROTECTED_INFEED: RuleMeta = RuleMeta {
    id: "EW-POT-025",
    message: key!("rule-ew-pot-025"),
    code: "005025",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-025: the wires that take their current from a supply before any protective device while the project states no
/// protection of that supply ([`ew_derive::unprotected_from`]): their size is that of their class and answers to
/// nothing. One finding per supply (the infeeds that come from one place), its targets the wires, which it names. For
/// the project's supply it asks for its upstream rating, for another one for a protective device in the drawing.
#[derive(Clone, Copy, Debug)]
pub struct UnprotectedInfeed;

impl Rule for UnprotectedInfeed {
    fn meta(&self) -> &'static RuleMeta {
        &UNPROTECTED_INFEED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut supplies: BTreeMap<(String, bool), BTreeSet<NamedWire>> = BTreeMap::new();
        for p in q.get::<PotentialPartition>(()).potentials() {
            let keys: BTreeSet<(String, bool)> = ew_derive::unprotected_from(q, p.id)
                .into_iter()
                .map(|i| (ew_derive::supply_origin(q, i.mark), i.of_project))
                .collect();
            if keys.is_empty() {
                continue;
            }
            let wires: Vec<NamedWire> = (owned_wires(q, p.id).iter())
                .map(|(w, _)| (wire_text(q, w), w.id))
                .collect();
            for key in keys {
                supplies.entry(key).or_default().extend(wires.iter().cloned());
            }
        }
        supplies
            .into_iter()
            .filter(|(_, wires)| !wires.is_empty())
            .map(|((origin, of_project), wires)| {
                let mut wires: Vec<NamedWire> = wires.into_iter().collect();
                wires.sort_by(|a, b| natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
                let more = wires.len().saturating_sub(SHOWN_WIRES);
                let shown = wires.iter().take(SHOWN_WIRES).map(|(n, _)| n.clone());
                let finding = Finding::new(
                    &UNPROTECTED_INFEED,
                    wires.iter().map(|(_, w)| Target::new(Kind::Connection, *w)),
                    format!("{}:{origin}", if of_project { "project" } else { "other" }),
                    origin.clone(),
                )
                .arg("supply", if origin.is_empty() { "none" } else { "named" })
                .arg("origin", origin)
                .arg("wires", named(shown, more))
                .arg("more", counted(more))
                .arg("count", one_or_many(wires.len()))
                .arg("form", if of_project { "project" } else { "other" });
                if of_project {
                    finding.with_fix(QuickFix {
                        label: text!("fix-open-project-supply"),
                        command: "props.project".to_owned(),
                        params: serde_json::json!({}),
                    })
                } else {
                    finding
                }
            })
            .collect()
    }
}
