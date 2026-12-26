// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of a potential, defined or not (doc 08 §14.4): Name, Type and Voltage, typed in place, each with where the
//! value comes from when no definition gives it; Fed from and Protected by, which the flow gives; and Gives, where a
//! part may be the source and does not say so.
//!
//! Not here: the command a typed text becomes (`potential_edit.rs`); the Potential row of a wire
//! (`connection_rows.rs`); the other rows of a definition, its fields' own.

use ew_commands::Command as _;
use ew_derive::{
    Attr, AttrSource, CpRef, FedFrom, Feed, FunctionCps, NameSource, PotentialFlow, PotentialId,
    PotentialNameOf, PotentialPartition, Q, cp_label, fed_from,
};
use ew_ids::{Id, Uuid};
use ew_schema::{Function, FunctionKind, Part, PotentialType};
use serde_json::Value;

use super::context::SheetCx;
use super::sections::{Built, derived, merge};
use super::{DerivedRow, Provenance, RowAction, RowValue, SourceLink, device_tag_text};
use crate::commands::DefinePotential;
use crate::output::fields::{Category, EditRoute, FieldReadOnly, FieldType, field_catalogue, spec_of};
use crate::output::potential_edit::{id_of_potential, lone_point, point_name, potential_of_id};

/// The members of a definition these rows stand for.
pub(super) const OWN_ROWS: [&str; 3] = ["name", "ptype", "voltage"];

/// The potentials of `targets` (definitions, or points of a potential without one), each once.
fn potentials_of(q: &Q, targets: &[Uuid]) -> Vec<PotentialId> {
    let mut out: Vec<PotentialId> = targets.iter().filter_map(|t| potential_of_id(q, *t)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The tag of the device `f` belongs to.
fn tag_of(q: &Q, f: Id<Function>) -> String {
    q.functions()
        .get(f)
        .and_then(|f| f.device)
        .map(|d| device_tag_text(q, d))
        .unwrap_or_default()
}

/// Where a type or a voltage comes from: typed (a definition), else in words.
fn source_of(q: &Q, source: &AttrSource) -> Provenance {
    Provenance::Derived {
        via: match source {
            AttrSource::Def(_) => return Provenance::Authored,
            AttrSource::Role(cp) => text!("via-pin-role", cp_label(q, *cp)),
            AttrSource::Output(cp) => text!("via-source-output", tag_of(q, cp.function)),
            AttrSource::OutputPin(cp) => {
                text!(
                    "via-output-pin",
                    ew_derive::cp_pin(q, *cp),
                    tag_of(q, cp.function)
                )
            }
            AttrSource::Propagated(f) => text!("via-fed-through", tag_of(q, *f)),
        },
    }
}

/// Where a printed name comes from.
fn source_of_name(q: &Q, source: &NameSource) -> Provenance {
    Provenance::Derived {
        via: match source {
            NameSource::Def(_) => return Provenance::Authored,
            NameSource::SourceIp(_) => text!("via-interruption-point"),
            NameSource::Supply { via } => text!("via-fed-through", tag_of(q, *via)),
            NameSource::Channel(_) => text!("via-plc-channel"),
            NameSource::Fallback(cp) => text!("via-pin-name", cp_label(q, *cp)),
        },
    }
}

/// Supply comes in here… beside a value no supply reaches (doc 08 §14.5 rule 4): the form on the terminals of the devices
/// no supply reaches, else on those of the potential `p` itself.
pub(super) fn supply_link(q: &Q, p: PotentialId) -> super::RowLink {
    let params = if q.get::<ew_derive::UnfedDevices>(()).is_empty() {
        serde_json::json!({ "potential": id_of_potential(p).to_string() })
    } else {
        serde_json::json!({})
    };
    super::RowLink {
        label: text!("note-action-supply-in"),
        actions: vec![("supply.unfed", params)],
    }
}

/// Whether the potential `p` is one pin of a device that no wire reaches. (A terminal has two sides, and an interruption
/// point can take a supply mark: a supply can come in at both without a wire.)
fn bare_pin(q: &Q, p: PotentialId) -> bool {
    let part = ew_derive::potential_part(q, p);
    let alone = match part.get(p) {
        Some(p) => (p.cps.len() == 1 && p.junctions.is_empty()).then(|| p.cps[0]),
        None => lone_point(q, id_of_potential(p)),
    };
    let Some(function) = alone.and_then(|cp| q.functions().get(cp.function)) else {
        return false;
    };
    let terminal =
        (function.device.and_then(|d| q.devices().get(d))).is_some_and(|d| d.aspects.terminal.is_some());
    !terminal && !matches!(function.kind, FunctionKind::Ip(_))
}

/// The output `cp` of a source in words: its device and what it gives.
fn output_words(q: &Q, cp: CpRef) -> crate::Text {
    let tag = tag_of(q, cp.function);
    match ew_derive::output_at(q, cp) {
        Some(o) => text!(
            "fed-from-output",
            tag,
            ew_derive::volts_text(o.voltage, o.ac_dc.as_ref())
        ),
        None => text!("fed-from-output-unknown", tag),
    }
}

/// What feeds a potential, in words, and the record that says it.
fn fed_words(q: &Q, p: PotentialId) -> (crate::Text, Option<SourceLink>) {
    let link = |id: Uuid, row: &str| {
        Some(SourceLink::Record {
            id,
            row: row.to_owned(),
        })
    };
    match fed_from(q, p) {
        // A pin without a wire has nothing a supply could reach it by.
        None if bare_pin(q, p) => (text!("fed-from-no-wire"), None),
        None => (text!("fed-from-nothing"), None),
        Some(FedFrom::Feeds(feeds)) => {
            let mut words: Vec<crate::Text> = Vec::new();
            for feed in &feeds {
                let one = match feed {
                    Feed::Mark(f) => match ew_derive::supply_origin(q, *f) {
                        // A mark that names no origin says nothing beside one that does.
                        origin if origin.is_empty() => continue,
                        origin => crate::Text::bare(origin),
                    },
                    Feed::Output(cp) => output_words(q, *cp),
                };
                if !words.contains(&one) {
                    words.push(one);
                }
            }
            let source = match feeds.as_slice() {
                [Feed::Output(cp)] => {
                    let device = q.functions().get(cp.function).and_then(|f| f.device);
                    device.and_then(|d| link(d.as_uuid(), "device/derived.tag"))
                }
                _ => None,
            };
            let comma = || crate::Text::bare(", ");
            let said = match words.len() {
                0 => text!("fed-from-mark"),
                1 => words.remove(0),
                _ => {
                    let items = words.into_iter().map(Into::into).collect();
                    crate::Text::bare(ew_l10n::List::new(items, comma(), comma()))
                }
            };
            (said, source)
        }
        Some(FedFrom::Through { from, via }) => (
            text!(
                "fed-from-through",
                q.get::<PotentialNameOf>(from).name.text.clone(),
                tag_of(q, via)
            ),
            link(id_of_potential(from), "potential_def/name"),
        ),
    }
}

/// The rows of the potentials `targets` name.
pub(super) fn potential_rows(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Vec<Built> {
    let potentials = potentials_of(q, targets);
    let defined = |p: &PotentialId| matches!(p, PotentialId::Def(_));
    // Several potentials are changed together where each has a definition; one without is named on its own.
    let apart = potentials.len() > 1 && !potentials.iter().all(defined);
    let route = if apart {
        EditRoute::ReadOnly(FieldReadOnly::Narrowed {
            why: text!("narrowed-potentials"),
        })
    } else {
        EditRoute::Command {
            command: DefinePotential::NAME.to_owned(),
        }
    };
    let flow = |p: &PotentialId| q.get::<PotentialFlow>(*p);
    let type_of_type = field_catalogue("potential_def")
        .and_then(|c| spec_of(&c, "ptype").map(|s| s.ty.clone()))
        .unwrap_or(FieldType::Text);
    let typed = |path: &'static str,
                 label: crate::Text,
                 category: Category,
                 ty: FieldType,
                 per: Vec<(Option<Value>, Provenance)>| {
        let authored = per.iter().any(|(v, p)| v.is_some() && *p == Provenance::Authored);
        let (value, provenance) = merge(cx, &ty, per);
        let mut actions = vec![RowAction::Edit];
        if authored && path != "name" {
            actions.push(RowAction::Clear);
        }
        let mut built = derived(DerivedRow {
            kind: "potential_def",
            name: path,
            label: label.into(),
            // One potential renamed is one name changed, however many definitions it has.
            partner: Some((path, route.clone(), path == "name" && potentials.len() > 1)),
            category,
            ty,
            value,
            provenance,
            actions,
        });
        built.row.key = format!("potential_def/{path}");
        built
    };
    let names = potentials
        .iter()
        .map(|p| {
            // A point no wire reaches yet: the name a person gave it, else none.
            if q.get::<PotentialPartition>(()).get(*p).is_none() {
                let given = lone_point(q, id_of_potential(*p)).and_then(|cp| point_name(q, cp));
                let via = text!("via-interruption-point");
                return given.map_or((None, Provenance::Authored), |name| {
                    (Some(Value::String(name)), Provenance::Derived { via })
                });
            }
            let name = q.get::<PotentialNameOf>(*p).name.clone();
            (Some(Value::String(name.text)), source_of_name(q, &name.source))
        })
        .collect();
    let types = potentials
        .iter()
        .map(|p| {
            let flow = flow(p);
            let ptype: Option<&Attr<_>> = flow.as_ref().as_ref().and_then(|e| e.ptype.as_ref());
            ptype.map_or((None, Provenance::Authored), |a| {
                (serde_json::to_value(&a.value).ok(), source_of(q, &a.source))
            })
        })
        .collect();
    let voltages = potentials
        .iter()
        .map(|p| {
            let flow = flow(p);
            let entry = flow.as_ref().as_ref();
            entry
                .and_then(|e| Some((e.voltage.as_ref()?, e.env.as_ref())))
                .map_or((None, Provenance::Authored), |(v, env)| {
                    let text = ew_derive::volts_text(v.value, env.and_then(|a| a.value.ac_dc.as_ref()));
                    (Some(Value::String(text)), source_of(q, &v.source))
                })
        })
        .collect();
    let mut out = vec![
        typed(
            "name",
            text!("field-word-name"),
            Category::Identity,
            FieldType::Text,
            names,
        ),
        typed(
            "ptype",
            text!("field-word-type"),
            Category::Electrical,
            type_of_type,
            types,
        ),
        typed(
            "voltage",
            text!("field-word-voltage"),
            Category::Electrical,
            FieldType::Text,
            voltages,
        ),
    ];
    // Why none of them opens stands at the one a person comes for, not in a tooltip.
    if apart && let Some(ptype) = out.iter_mut().find(|b| b.row.key == "potential_def/ptype") {
        ptype.row.note = Some(text!("note-potentials-apart"));
    }
    out.push(fed_row(q, cx, &potentials));
    if let [p] = potentials.as_slice() {
        out.extend(gives_row(q, *p));
    }
    out.push(protected_row(q, cx, &potentials));
    out
}

/// Protected by (doc 08 §4.2.1): the protective device, with a word where it states no rated current, or the supply that
/// states its own protection, with that.
fn protected_row(q: &Q, cx: &SheetCx<'_>, potentials: &[PotentialId]) -> Built {
    let by: Vec<Option<crate::Text>> = (potentials.iter())
        .map(|p| {
            let protected = ew_derive::protected(q, *p);
            let by = protected.by?;
            Some(match (by, protected.rating) {
                (ew_derive::Protector::Supply(_), Some(r)) => {
                    text!(
                        "protected-by-supply",
                        by.words(q),
                        ew_l10n::TextArg::Measured(r.current.to_string())
                    )
                }
                (ew_derive::Protector::Device(_), None) => text!("protected-by-unrated", by.words(q)),
                _ => crate::Text::bare(by.words(q).english()),
            })
        })
        .collect();
    let per = (by.iter())
        .map(|by| {
            let via = text!("via-connectivity");
            (
                by.as_ref().map(|by| Value::String(by.english())),
                Provenance::Derived { via },
            )
        })
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let mut built = derived(DerivedRow {
        kind: "potential_def",
        name: "protected_by",
        label: text!("field-word-protected-by").into(),
        partner: None,
        category: Category::Electrical,
        ty: FieldType::Text,
        value,
        provenance,
        actions: Vec::new(),
    });
    // One value for all is given in words once.
    if let (RowValue::One { .. }, Some(Some(words))) = (&built.row.value, by.first()) {
        built.row.words = vec![words.clone()];
    }
    built
}

/// Fed from (doc 08 §14.4 rule 7): what the flow comes from, or "nothing".
fn fed_row(q: &Q, cx: &SheetCx<'_>, potentials: &[PotentialId]) -> Built {
    let fed: Vec<(crate::Text, Option<SourceLink>)> = potentials.iter().map(|p| fed_words(q, *p)).collect();
    let per = fed
        .iter()
        .map(|(words, _)| {
            let via = if words.key() == "fed-from-nothing" {
                text!("via-unfed")
            } else {
                text!("via-connectivity")
            };
            (Some(Value::String(words.english())), Provenance::Derived { via })
        })
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let mut built = derived(DerivedRow {
        kind: "potential_def",
        name: "fed_from",
        label: text!("field-word-fed-from").into(),
        partner: None,
        category: Category::Electrical,
        ty: FieldType::Text,
        value,
        provenance,
        actions: Vec::new(),
    });
    if let (RowValue::One { .. }, Some((_, source))) = (&built.row.value, fed.first()) {
        built.row.source.clone_from(source);
    }
    // Where nothing feeds it, the way to say what does.
    if let ([p], [(words, _)]) = (potentials, fed.as_slice()) {
        built.row.link = match ew_derive::supply_marks(q, *p).first() {
            _ if words.key() == "fed-from-nothing" => Some(supply_link(q, *p)),
            // Where it comes in, the way to change an infeed: the one at the place it was picked at, which the window
            // knows, else the first.
            Some(f) => Some(super::RowLink {
                label: text!("note-action-supply-in"),
                actions: vec![(
                    "supply.unfed",
                    serde_json::json!({
                        "potential": id_of_potential(*p).to_string(),
                        "infeed": f.to_string(),
                    }),
                )],
            }),
            None => None,
        };
    }
    built.row.words = fed.into_iter().map(|(words, _)| words).collect();
    if matches!(built.row.value, RowValue::One { .. }) {
        built.row.words.truncate(1);
    }
    built
}

/// The pin on the potential `p` whose part does not say what it gives, with the part: a box's that says it carries L+, L
/// or a phase, or a PLC card's digital output. A card's pins that carry L+ are its supply pins.
fn silent_pin(q: &Q, p: PotentialId) -> Option<(CpRef, Id<Part>)> {
    use PotentialType::{L, L1, L2, L3, LPlus};
    let part = ew_derive::potential_part(q, p);
    part.get(p)?.cps.iter().find_map(|cp| {
        let function = q.functions().get(cp.function)?;
        let copy = ew_derive::main_part(q, function.device?)?;
        let cps = q.get::<FunctionCps>(cp.function);
        let pin = cps.iter().find(|c| c.idx == cp.idx && c.pin.is_some())?;
        let silent = matches!(function.kind, FunctionKind::BlackBox)
            && matches!(pin.potential_role, Some(L | L1 | L2 | L3 | LPlus))
            && !pin.source_output
            && copy.item.sections.plc.is_none();
        (silent || ew_derive::silent_channel(q, *cp)).then_some((*cp, copy.id))
    })
}

/// Gives, under Fed from while nothing feeds the potential `p` and a part of one's own may be what does (doc 08 §14.4
/// rule 7): the pin that does not say what it gives, with the way to say it in Parts.
fn gives_row(q: &Q, p: PotentialId) -> Option<Built> {
    if fed_from(q, p).is_some() {
        return None;
    }
    let (cp, part) = silent_pin(q, p)?;
    let words = text!("gives-not-given", cp_label(q, cp));
    let mut built = derived(DerivedRow {
        kind: "potential_def",
        name: "gives",
        label: text!("field-word-gives").into(),
        partner: None,
        category: Category::Electrical,
        ty: FieldType::Text,
        value: RowValue::One {
            json: Value::Null,
            text: words.english(),
        },
        provenance: Provenance::Derived {
            via: text!("via-part"),
        },
        actions: Vec::new(),
    });
    built.row.words = vec![words];
    built.row.link = Some(super::RowLink {
        label: text!("air-link-edit-part"),
        actions: vec![(
            "parts.open",
            serde_json::json!({
                "part": format!("id:{}", part.as_uuid()),
                "field": "cp_pattern[].output.voltage",
            }),
        )],
    });
    Some(built)
}
