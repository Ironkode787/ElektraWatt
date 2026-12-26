// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-POT-025 (doc 08 §4.2.1): the wires a supply reaches before any protective device, where nothing states what
//! protects that supply, and those behind a protective device that states no rated current.

use super::*;
use crate::rules::system::{counted, named, one_or_many};
use ew_derive::WireSupply;

/// How many wires the finding names; the rest are counted.
const SHOWN_WIRES: usize = 6;

/// A wire's name with the wire.
type NamedWire = (String, Id<Connection>);

/// EW-POT-025 "Wires whose protection is not known" (doc 08 §4.2.1): safety, o r, warning, project.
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

/// EW-POT-025: the wires of a mains or a control circuit that a supply reaches before any protective device, over a device
/// whose inside is not known too, while nothing states the protection of that supply ([`ew_derive::Protected::open`]):
/// their size does not answer to it. One finding per supply (the infeeds that come from one place, or a device that gives a
/// voltage), its targets the wires, which it names. It asks for that protection at the one place where that supply states
/// it. One finding likewise per protective device before such wires that states no rated current
/// ([`ew_derive::Protected::unrated`]).
#[derive(Clone, Copy, Debug)]
pub struct UnprotectedInfeed;

/// Where the protection of a finding's wires is stated.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Stated {
    /// In Project properties.
    Project,
    /// In the drawing: the infeeds from this place.
    Drawing(String),
    /// At the device that gives the voltage.
    Device(Id<Device>),
    /// At the protective device: its rated current.
    Protection(Id<Device>),
}

/// The form, the discriminator and the fix of a finding whose device `d` states the current that is asked for: its row
/// `row` in Properties, named by `label`, or the dialog that gives it a part.
fn at_device(
    q: &Q,
    d: Id<Device>,
    role: &str,
    label: ew_l10n::Text,
    row: &str,
) -> (&'static str, String, Option<QuickFix>) {
    let (form, label, row) = if ew_derive::main_part(q, d).is_some() {
        ("device", label, row)
    } else {
        ("bare", text!("fix-choose-part"), "device/parts")
    };
    let fix = QuickFix {
        label,
        command: "props.edit".to_owned(),
        params: serde_json::json!({ "record": d.to_string(), "row": row }),
    };
    (form, format!("{role}:{d}"), Some(fix))
}

impl Rule for UnprotectedInfeed {
    fn meta(&self) -> &'static RuleMeta {
        &UNPROTECTED_INFEED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut supplies: BTreeMap<Stated, (String, BTreeSet<NamedWire>)> = BTreeMap::new();
        for p in q.get::<PotentialPartition>(()).potentials() {
            let protected = ew_derive::protected(q, p.id);
            let unrated =
                (protected.unrated.iter()).map(|d| (ew_derive::short_tag(q, *d), Stated::Protection(*d)));
            let stated: Vec<(String, Stated)> = (protected.open())
                .map(|supply| {
                    let place = supply.place(q);
                    let at = match supply {
                        WireSupply::Project => Stated::Project,
                        WireSupply::Mark(_) => Stated::Drawing(place.clone()),
                        WireSupply::Device(d) => Stated::Device(d),
                    };
                    (place, at)
                })
                .chain(unrated)
                .collect();
            if stated.is_empty() || !ew_derive::takes_current(q, p.id) {
                continue;
            }
            let wires: Vec<NamedWire> = (owned_wires(q, p.id).iter())
                .map(|(w, _)| (wire_text(q, w), w.id))
                .collect();
            for (place, at) in stated {
                let of = supplies.entry(at).or_insert_with(|| (place, BTreeSet::new()));
                of.1.extend(wires.iter().cloned());
            }
        }
        supplies
            .into_iter()
            .filter(|(_, (_, wires))| !wires.is_empty())
            .map(|(at, (place, wires))| {
                let mut wires: Vec<NamedWire> = wires.into_iter().collect();
                wires.sort_by(|a, b| natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
                let more = wires.len().saturating_sub(SHOWN_WIRES);
                let shown = wires.iter().take(SHOWN_WIRES).map(|(n, _)| n.clone());
                let (form, discriminator, fix) = match &at {
                    Stated::Project => {
                        let fix = QuickFix {
                            label: text!("fix-open-project-supply"),
                            command: "props.project".to_owned(),
                            params: serde_json::json!({}),
                        };
                        ("project", format!("project:{place}"), Some(fix))
                    }
                    Stated::Drawing(_) => ("other", format!("other:{place}"), None),
                    Stated::Device(d) => at_device(
                        q,
                        *d,
                        "device",
                        text!("fix-type-output-current"),
                        "device/derived.tech.output_current",
                    ),
                    Stated::Protection(d) => at_device(
                        q,
                        *d,
                        "protection",
                        text!("fix-type-rated-current"),
                        "device/derived.tech.rated_current",
                    ),
                };
                let protection = match at {
                    Stated::Protection(_) => "unrated",
                    _ => "supply",
                };
                let finding = Finding::new(
                    &UNPROTECTED_INFEED,
                    wires.iter().map(|(_, w)| Target::new(Kind::Connection, *w)),
                    discriminator,
                    place.clone(),
                )
                .arg("protection", protection)
                .arg("supply", if place.is_empty() { "none" } else { "named" })
                .arg("origin", place)
                .arg("wires", named(shown, more))
                .arg("more", counted(more))
                .arg("count", one_or_many(wires.len()))
                .arg("form", form);
                match fix {
                    Some(fix) => finding.with_fix(fix),
                    None => finding,
                }
            })
            .collect()
    }
}
