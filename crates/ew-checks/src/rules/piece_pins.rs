// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pins of a device's pieces (doc 14 §5.2.3, rule 1): EW-CORE-087, a piece that stands with its function's own names
//! while its part names pins, and EW-CORE-088, something attached at a pin the piece does not have.
//!
//! A part made before that rule printed the part's other pins on such a piece; both name what a project made then
//! shows otherwise now.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{FunctionCps, Q, cp_label};
use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::Part;
use ew_schema::{Bond, Channel, Connection, Function, Kind, Medium, MediumDef, PotentialDef};
use ew_schema::{PiecePins, template_entry_of_function};

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::listed;
use crate::rules::term::full_tag;

/// EW-CORE-087 "Piece with standard pin names" (doc 15 §4.2): hygiene, o r, info, device.
pub const STANDARD_PIN_NAMES: RuleMeta = RuleMeta {
    id: "EW-CORE-087",
    message: key!("rule-ew-core-087"),
    code: "105087",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-CORE-088 "Attached at no pin" (doc 15 §4.2): conflict, o r, error, project.
pub const ATTACHED_AT_NO_PIN: RuleMeta = RuleMeta {
    id: "EW-CORE-088",
    message: key!("rule-ew-core-088"),
    code: "105088",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// The piece `function` follows: its part copy, the part and the piece's index.
fn piece_of(q: &Q, function: &Function) -> Option<(Id<Part>, Part, usize)> {
    let device = q.devices().get(function.device?)?;
    let parts = q.parts();
    let held: Vec<_> = (device.parts.iter())
        .filter_map(|u| Some((u.part.copy, u.added, parts.get(u.part.copy)?.clone())))
        .collect();
    let uses = held.iter().map(|(id, added, c)| (*id, *added, &c.item));
    let (copy, part, n) = template_entry_of_function(uses, function.added, function.template_entry, |t| {
        ew_ids::v5::lib_copy_id::<ew_schema::FnDef>(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
            == function.def
    })?;
    Some((copy, part.clone(), n))
}

/// The piece of function `f` in words: by the name of the symbol it is drawn with ("piece “Coil, rectangular”"), else
/// "piece".
fn piece_words(q: &Q, f: Id<Function>, function: &Function) -> TextArg {
    let symbols = q.symbols();
    let drawn = (q.idx().reps_of_function(f))
        .filter_map(|r| symbols.get(q.reps().get(r)?.symbol))
        .find(|s| {
            let of = &s.item.fndef;
            ew_ids::v5::lib_copy_id::<ew_schema::FnDef>(of.library.as_uuid(), of.item.as_uuid())
                == function.def
        });
    match drawn {
        Some(s) if s.item.name.neutral_or_first().is_some() => {
            text!("word-piece-drawn", TextArg::Ml(s.item.name.clone())).into()
        }
        _ => text!("word-piece").into(),
    }
}

/// EW-CORE-087: a piece on a function with points that lists no pin, of a device whose part names pins (doc 14 §5.2.3
/// rule 1). One finding per device and piece: targets the device and its function, discriminator the piece's number.
#[derive(Clone, Copy, Debug)]
pub struct StandardPinNames;

impl Rule for StandardPinNames {
    fn meta(&self) -> &'static RuleMeta {
        &STANDARD_PIN_NAMES
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut said = BTreeSet::new();
        let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
        functions.sort();
        for f in functions {
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            let Some((copy, part, n)) = piece_of(q, function) else {
                continue;
            };
            let def = q.fndefs().get(function.def);
            let points = part.function_template[n].pins(def.map(|d| &d.item)) == PiecePins::Points;
            if !points || part.cp_pattern.is_empty() || !said.insert((copy, n)) {
                continue;
            }
            let names: Vec<String> = (q.get::<FunctionCps>(f).iter())
                .map(|c| c.designation.clone())
                .collect();
            let tag = full_tag(q, device, ew_derive::text::record_name(Kind::Device));
            out.push(
                Finding::new(
                    &STANDARD_PIN_NAMES,
                    [Target::new(Kind::Device, device), Target::new(Kind::Function, f)],
                    format!("{} {n}", part.part_number.as_str()),
                    tag.clone(),
                )
                .arg("device", tag)
                .arg("part", part.part_number.as_str())
                .arg("piece", piece_words(q, f, function))
                .arg("names", listed(names)),
            );
        }
        out
    }
}

/// What is attached to a device's function, for the message: its kind's word and what names it.
enum What {
    Wire(Id<Connection>, TextArg),
    Tube(Id<Connection>, TextArg),
    Potential(Id<PotentialDef>, TextArg),
    Medium(Id<MediumDef>, TextArg),
    Bond(Id<Bond>),
    Channel(Id<Channel>, TextArg),
}

impl What {
    fn said(self) -> (&'static str, TextArg, Target) {
        match self {
            What::Wire(id, to) => ("wire", to, Target::new(Kind::Connection, id)),
            What::Tube(id, to) => ("tube", to, Target::new(Kind::Connection, id)),
            What::Potential(id, name) => ("potential", name, Target::new(Kind::PotentialDef, id)),
            What::Medium(id, name) => ("medium", name, Target::new(Kind::MediumDef, id)),
            What::Bond(id) => ("bond", String::new().into(), Target::new(Kind::Bond, id)),
            What::Channel(id, name) => ("channel", name, Target::new(Kind::Channel, id)),
        }
    }
}

/// Everything attached to a function, with the index it names.
fn attached(q: &Q) -> Vec<((Id<Function>, u16), What)> {
    use ew_schema::Endpoint;
    let cp = |e: &Endpoint| match e {
        Endpoint::Cp(f, idx) => Some((*f, *idx)),
        _ => None,
    };
    let end = |e: &Endpoint| -> TextArg {
        match cp(e) {
            Some((f, idx)) => cp_label(q, ew_derive::CpRef::new(f, idx)).into(),
            None => text!("word-a-junction").into(),
        }
    };
    let mut out = Vec::new();
    for (id, c) in q.connections().iter() {
        let tube = matches!(c.kind, ew_schema::ConnectionKind::Fluid(_));
        for (at, other) in [(&c.a, &c.b), (&c.b, &c.a)] {
            if let Some(at) = cp(at) {
                let to = end(other);
                out.push((
                    at,
                    if tube {
                        What::Tube(id, to)
                    } else {
                        What::Wire(id, to)
                    },
                ));
            }
        }
    }
    for (id, p) in q.table::<PotentialDef>().iter() {
        out.extend(cp(&p.at).map(|at| (at, What::Potential(id, p.name.as_str().into()))));
    }
    for (id, m) in q.table::<MediumDef>().iter() {
        let name = q
            .table::<Medium>()
            .get(m.medium)
            .map(|m| TextArg::Ml(m.name.clone()));
        out.extend(cp(&m.at).map(|at| (at, What::Medium(id, name.unwrap_or_else(|| String::new().into())))));
    }
    for (id, b) in q.table::<Bond>().iter() {
        out.extend(
            [&b.a, &b.b]
                .into_iter()
                .filter_map(cp)
                .map(|at| (at, What::Bond(id))),
        );
    }
    for (id, c) in q.table::<Channel>().iter() {
        let words = || {
            let module = crate::rules::device_tag(q, c.module).english();
            ew_derive::text::channel_of_module(c.number.to_string(), module)
        };
        let at = c.binding.as_ref().and_then(cp);
        out.extend(at.map(|at| (at, What::Channel(id, words().into()))));
    }
    out
}

/// EW-CORE-088: a wire, a tube, a potential, a medium, a bond or a channel at an index its function has no connection
/// point of. It is in no net; the file keeps it. A function whose definition the project does not hold is
/// EW-CORE-008's. One finding per thing attached and end: targets the thing (and the device, where it is no line), discriminator the index. Quick
/// fix for a line, a potential and a bond: Take it off, as an end at no pin is not drawn.
#[derive(Clone, Copy, Debug)]
pub struct AttachedAtNoPin;

impl Rule for AttachedAtNoPin {
    fn meta(&self) -> &'static RuleMeta {
        &ATTACHED_AT_NO_PIN
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut lost: BTreeMap<(Id<Function>, u16), Vec<What>> = BTreeMap::new();
        for ((f, idx), what) in attached(q) {
            let held =
                (q.functions().get(f)).is_some_and(|f| f.device.is_some() && q.fndefs().get(f.def).is_some());
            if held && !q.get::<FunctionCps>(f).iter().any(|c| c.idx == idx) {
                lost.entry((f, idx)).or_default().push(what);
            }
        }
        let mut out = Vec::new();
        for ((f, idx), whats) in lost {
            let Some((function, device)) = (q.functions().get(f)).and_then(|f| Some((f, f.device?))) else {
                continue;
            };
            // The pin as the part names it, where it still has one of this index.
            let pin = piece_of(q, function).and_then(|(_, p, _)| {
                p.cp_pattern
                    .iter()
                    .find(|c| c.idx == idx)
                    .map(|c| c.designation.to_string())
            });
            let tag = full_tag(q, device, ew_derive::text::record_name(Kind::Device));
            for what in whats {
                let drawn = matches!(what, What::Wire(..) | What::Tube(..));
                let (kind, name, target) = what.said();
                let fix = match target.kind {
                    Kind::Connection | Kind::PotentialDef | Kind::Bond => Some(QuickFix {
                        label: text!("fix-take-off"),
                        command: "edit.delete".to_owned(),
                        params: serde_json::json!({
                            "targets": [{"kind": target.kind.name(), "id": target.id.to_string()}],
                        }),
                    }),
                    _ => None,
                };
                // A line is what is taken off, so Go to selects it alone; anything else is found at its device.
                let mut targets = vec![target];
                if !drawn {
                    targets.extend([Target::new(Kind::Device, device), Target::new(Kind::Function, f)]);
                }
                let mut finding =
                    Finding::new(&ATTACHED_AT_NO_PIN, targets, format!("cp {idx}"), tag.clone())
                        .arg("device", tag.clone())
                        .arg("what", kind)
                        .arg("name", name)
                        .arg("named", if pin.is_some() { "yes" } else { "no" })
                        .arg("pin", pin.clone().unwrap_or_default())
                        .arg("piece", piece_words(q, f, function));
                finding.fix = fix;
                out.push(finding);
            }
        }
        out
    }
}
