// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A connection's derived rows: the seven wire properties with their sources, the wire's length, its two ends, the
//! wire number, the potential (also an interruption point's) and the route in frame cells.
//!
//! Not here: a bus line's rows (`bus_rows.rs`); a fluid line's rows (`fluid_rows.rs`).

use std::collections::BTreeSet;

use ew_commands::Command as _;
use ew_derive::{
    EndTreatment, NameSource, PotentialNameOf, PotentialPartition, PropSource, Q, TreatedBy, WireLength,
    WireNumbers, WireRecordSet, cp_label,
};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{Connection, Function, Kind};
use serde_json::Value;

use super::DerivedRow;
use super::bus_rows::bus_line_rows;
use super::context::SheetCx;
use super::header::record_title;
use super::sections::{Built, derived, merge, profile_name};
use super::selection::wires_of;
use super::{CABLE_SOURCE_ROW, Provenance, RowAction, RowValue, SourceLink, device_tag_text, ml_text};
use crate::Session;
use crate::commands::SetFields;
use crate::output::fields::{Category, EditRoute, FieldType};

/// Doc 16a §8.5: the route points of connection `c` as the frame cells they lie in (`D5`), as
/// cross-references print them, never as nanometres; a point outside the frame grid by its two lengths.
pub(super) fn route_in_cells(q: &Q, c: Id<Connection>, built: &mut [Built]) {
    let Some(conn) = q.connections().get(c) else {
        return;
    };
    for b in built.iter_mut() {
        let Some(i) = b
            .row
            .path
            .strip_prefix("route[")
            .and_then(|r| r.strip_suffix(']'))
            .and_then(|i| i.parse::<usize>().ok())
        else {
            continue;
        };
        let (Some(point), RowValue::One { text, .. }) = (conn.route.get(i), &mut b.row.value) else {
            continue;
        };
        let cell = conn
            .page
            .and_then(|page| q.get::<ew_derive::CellOf>((page, *point)).as_ref().clone());
        *text = cell.map_or_else(
            || crate::output::fields::point_text(point.x.0, point.y.0, crate::output::layout_edit::comma(q)),
            |cell| cell.to_string(),
        );
    }
}

/// The potential name of a connection's first end, if it has one.
pub(super) fn potential_of(q: &Q, conn: &Connection) -> Option<ew_derive::PotentialId> {
    let partition = q.get::<PotentialPartition>(());
    [&conn.a, &conn.b]
        .into_iter()
        .filter_map(EndpointKey::of)
        .find_map(|at| partition.potential_at(at).map(|p| p.id))
}

/// The Potential row of a `kind` section whose targets end at `ends` (a wire's two ends, an interruption point's
/// connection point): the name of the potential at each target, from its definition or from the connectivity;
/// the definition is where its name, type and voltage are set.
pub(super) fn potential_row(q: &Q, cx: &SheetCx<'_>, kind: &str, ends: &[Vec<EndpointKey>]) -> Built {
    let partition = q.get::<PotentialPartition>(());
    let mut per = Vec::new();
    let mut found = BTreeSet::new();
    for ends in ends {
        let Some(p) = ends.iter().find_map(|at| partition.potential_at(*at)) else {
            found.insert(None);
            per.push((
                None,
                Provenance::Derived {
                    via: text!("via-connectivity"),
                },
            ));
            continue;
        };
        found.insert(Some(crate::output::potential_edit::id_of_potential(p.id)));
        let names = q.get::<PotentialNameOf>(p.id);
        let via = match names.name.source {
            NameSource::Def(def) => {
                let at = q
                    .potential_defs()
                    .get(def)
                    .and_then(|d| EndpointKey::of(&d.at))
                    .and_then(ew_derive::CpRef::of)
                    .map(|cp| cp_label(q, cp))
                    .unwrap_or_default();
                text!("via-potential-definition-at", at)
            }
            _ => text!("via-connectivity"),
        };
        per.push((
            Some(Value::String(names.name.text.clone())),
            Provenance::Derived { via },
        ));
    }
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let mut built = derived(DerivedRow {
        kind,
        name: "potential",
        label: text!("field-word-potential").into(),
        partner: None,
        category: Category::Electrical,
        ty: FieldType::Text,
        value,
        provenance,
        actions: Vec::new(),
    });
    if let [Some(potential)] = found.into_iter().collect::<Vec<_>>().as_slice() {
        built.row.source = Some(SourceLink::Record {
            id: *potential,
            row: "potential_def/name".into(),
        });
    }
    built
}

/// The connection points of the interruption point `f`; none for another function.
pub(super) fn ip_ends(q: &Q, f: Id<Function>) -> Vec<EndpointKey> {
    if !q
        .functions()
        .get(f)
        .is_some_and(|x| matches!(x.kind, ew_schema::FunctionKind::Ip(_)))
    {
        return Vec::new();
    }
    q.get::<ew_derive::FunctionCps>(f)
        .iter()
        .map(|cp| EndpointKey::Cp(f, cp.idx))
        .collect()
}

/// The records of the potential at the first of `ends` that lies on one: its definitions in ID order, else the ID it is
/// picked by there. None at a fluid port: a potential is electrical.
pub(super) fn potential_records(q: &Q, ends: &[EndpointKey]) -> Vec<Uuid> {
    let fluid = |at: &EndpointKey| {
        matches!(at, EndpointKey::Cp(f, idx) if q.get::<ew_derive::FunctionCps>(*f).iter()
            .any(|c| c.idx == *idx && ew_derive::is_fluid(&c.discipline)))
    };
    let partition = q.get::<PotentialPartition>(());
    let Some((at, p)) = ends
        .iter()
        .filter(|at| !fluid(at))
        .find_map(|at| Some((*at, partition.potential_at(*at)?)))
    else {
        return Vec::new();
    };
    if p.defs.is_empty() {
        crate::output::potential_edit::potential_at(q, at)
            .into_iter()
            .collect()
    } else {
        p.defs.iter().map(|d| d.as_uuid()).collect()
    }
}

impl Session {
    /// A connection's derived rows: the seven wire properties, the length, the wire number and the potential.
    pub(super) fn derived_rows_of_connection(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Vec<Built> {
        let fields_set = |kind: &str, path: &str| EditRoute::FieldsSet {
            kind: kind.to_owned(),
            path: path.to_owned(),
        };
        let editable = |path: &str| Self::editable(Kind::Connection, path);
        let mut out = Vec::new();
        let conns: Vec<Id<Connection>> = targets.iter().map(|t| Id::from_uuid(*t)).collect();
        let numbers = q.get::<WireNumbers>(());
        // The seven wire properties.
        type Getter = fn(&ew_derive::EffectiveProps) -> Option<(Value, PropSource)>;
        macro_rules! prov {
            ($p:expr) => {
                $p.as_ref().and_then(|p| {
                    serde_json::to_value(&p.value)
                        .ok()
                        .map(|v| (v, p.source.clone()))
                })
            };
        }
        let props: [(&str, crate::Text, &str, FieldType, Getter); 7] = [
            (
                "csa",
                text!("field-word-csa"),
                "overrides.csa",
                FieldType::Csa,
                |e| prov!(e.csa),
            ),
            (
                "colour",
                text!("field-word-colour"),
                "overrides.colour",
                FieldType::Colour,
                |e| prov!(e.colour),
            ),
            (
                "wire_part",
                text!("field-word-wire-part"),
                "overrides.wire_part",
                FieldType::Link { kind: "part".into() },
                |e| prov!(e.wire_part),
            ),
            (
                "insulation",
                text!("field-word-insulation"),
                "overrides.insulation",
                FieldType::Ident,
                |e| prov!(e.insulation),
            ),
            (
                "function",
                text!("field-word-function"),
                "overrides.function",
                FieldType::Ident,
                |e| prov!(e.function),
            ),
            (
                "shielded",
                text!("field-word-shielded"),
                "overrides.flags.shielded",
                FieldType::Bool,
                |e| prov!(e.shielded),
            ),
            (
                "twisted",
                text!("field-word-twisted"),
                "overrides.flags.twisted",
                FieldType::Bool,
                |e| prov!(e.twisted),
            ),
        ];
        for (name, label, path, ty, get) in props {
            let mut per = Vec::new();
            let mut can_override = false;
            let mut can_reset = false;
            let mut links: Vec<Option<SourceLink>> = Vec::new();
            // What no supply takes from the value, said once under it, with the way to a supply (doc 08 §14.5 rule 4).
            let mut unfed: Option<crate::Text> = None;
            for c in &conns {
                let wires = wires_of(q, *c);
                let first = wires.first().and_then(|(_, e)| get(e));
                // Two wires with different values: varies.
                let distinct: BTreeSet<String> = wires
                    .iter()
                    .map(|(_, e)| get(e).map_or_else(|| "null".into(), |(v, _)| v.to_string()))
                    .collect();
                let Some((value, source)) = first else {
                    per.push((None, Provenance::Authored));
                    can_override = true;
                    continue;
                };
                if distinct.len() > 1 {
                    per.push((
                        Some(Value::String(format!("‹{}›", distinct.len()))),
                        Provenance::Varies {
                            count: distinct.len(),
                        },
                    ));
                    can_override = true;
                    continue;
                }
                let class = wires.first().and_then(|(_, e)| e.class.clone());
                let potential_id = q.connections().get(*c).and_then(|conn| potential_of(q, conn));
                let potential = potential_id
                    .map(|p| q.get::<PotentialNameOf>(p).name.text.clone())
                    .unwrap_or_else(|| "?".into());
                // The source a person can go to: none for the wire's own override.
                let link = (!matches!(&source, PropSource::Override(at) if at == c))
                    .then(|| source_link(q, &source, name));
                if !links.contains(&link) {
                    links.push(link);
                }
                // Why no protective device's rating sizes (or checks) the wire's size (doc 08 §4.2); a PE wire takes
                // its ends' ratings and is not said.
                let pe = matches!(class, Some(ew_schema::CircuitClass::Pe));
                let unrated = (name == "csa" && !pe)
                    .then(|| ew_derive::unrated(q, *c))
                    .flatten();
                // A colour of the built-in default in a project with a colour profile says which is true: the potential
                // has a type no row of the profile gives a colour for, or it has no type, as no supply and no
                // definition of it names one. Without a profile the built-in default's own words say so.
                let colour_why = (name == "colour"
                    && source.level() == 0
                    && q.project().settings.extra.contains_key("colour_profile"))
                .then(|| {
                    let typed = potential_id
                        .is_some_and(|p| ew_derive::ProfileKey::of_potential(q, p).attrs().ptype.is_some());
                    if typed {
                        text!("via-colour-no-row")
                    } else {
                        unfed.get_or_insert_with(|| text!("note-colour-untyped"));
                        text!("via-colour-untyped")
                    }
                });
                let provenance = match &source {
                    // A size set by hand behind a breaker no supply reaches is checked against no rating: said.
                    PropSource::Override(at) if at == c => {
                        can_reset = true;
                        if let Some(ew_derive::Unrated::UnfedProtection(device)) = unrated {
                            unfed.get_or_insert_with(|| {
                                text!("note-no-supply-device", device_tag_text(q, device))
                            });
                        }
                        Provenance::Overridden {
                            note: text!("via-override-cdp"),
                        }
                    }
                    PropSource::Override(at) => {
                        can_override = true;
                        let note = numbers.number(*at).map_or_else(
                            || text!("via-override-on-another"),
                            |n| text!("via-override-on", n.label.clone()),
                        );
                        Provenance::Overridden { note }
                    }
                    // A core's cross-section and colour are the cable's: changed at the cable.
                    other @ PropSource::Conductor(_) => Provenance::Derived {
                        via: prop_via(q, other, &potential, class.as_ref()),
                    },
                    other => {
                        can_override = true;
                        let via =
                            colour_why.unwrap_or_else(|| prop_via(q, other, &potential, class.as_ref()));
                        // A size from the profile that no protective device's rating sizes says why at the size: a
                        // device that nothing feeds, no supply, or no protective device upstream.
                        let why = unrated.filter(|_| other.level() < 3).map(|why| match why {
                            ew_derive::Unrated::UnfedProtection(device) => {
                                unfed.get_or_insert_with(|| {
                                    text!("note-no-supply-device", device_tag_text(q, device))
                                });
                                text!("via-no-supply")
                            }
                            ew_derive::Unrated::NoSupply => {
                                unfed.get_or_insert_with(|| text!("note-no-supply"));
                                text!("via-no-supply")
                            }
                            ew_derive::Unrated::NoProtection => text!("via-no-protection"),
                            ew_derive::Unrated::UnratedProtection(device) => {
                                text!("via-unrated-protection", device_tag_text(q, device))
                            }
                        });
                        Provenance::Derived {
                            via: super::via_joined(std::iter::once(via.clone()).chain(why)).unwrap_or(via),
                        }
                    }
                };
                per.push((Some(value), provenance));
            }
            let (value, provenance) = merge(cx, &ty, per);
            let mut actions = Vec::new();
            if can_override {
                actions.push(RowAction::Override);
            }
            if can_reset {
                actions.push(RowAction::Reset);
            }
            let settable = if name == "shielded" || name == "twisted" {
                "overrides.flags"
            } else {
                path
            };
            let route = match editable(settable) {
                EditRoute::FieldsSet { .. } => fields_set("connection", settable),
                other => other,
            };
            let varies = matches!(provenance, Provenance::Varies { .. });
            let mut built = derived(DerivedRow {
                kind: "connection",
                name,
                label: label.into(),
                partner: Some((path, route, false)),
                category: Category::Electrical,
                ty,
                value,
                provenance,
                actions,
            });
            if let ([Some(link)], false) = (links.as_slice(), varies) {
                built.row.source = Some(link.clone());
            }
            if let (Some(why), false) = (unfed, varies) {
                built.row.note = Some(why);
                let potential = conns
                    .first()
                    .and_then(|c| potential_of(q, q.connections().get(*c)?));
                built.row.link = potential.map(|p| super::potential_rows::supply_link(q, p));
            }
            out.push(built);
        }
        out.push(length_row(q, cx, &conns));
        out.extend(way_row(q, &conns));
        out.extend(end_rows(q, cx, &conns));
        // The wire number (doc 08 §5.6): one row, a number the program gave a plain value that can be typed over, a
        // number of one's own with the chip `frozen`, the potential's code under the scheme by potential with the
        // chip `derived`; under it one line of what the person may not know at that moment.
        let mut per = Vec::new();
        let (mut any_frozen, mut any_given) = (false, false);
        let per_potential = q.get::<ew_derive::DrawingSettingsQ>(()).per_potential;
        // A wire's every stretch is one wire: its number is that of the wire's carrier, not one per stretch; a stretch
        // it shares with other wires carries another's. A wire without a connection of its own shows the number of
        // its record.
        let records = q.get::<WireRecordSet>(());
        let one = one_wire(&records, &conns);
        let own = one
            .and_then(|r| r.own().first().copied())
            .filter(|w| conns.contains(w));
        let provenance_of = |frozen: bool| {
            if frozen {
                Provenance::Frozen {
                    note: text!("via-frozen"),
                }
            } else if per_potential {
                Provenance::Derived {
                    via: text!("via-wire-numbering"),
                }
            } else {
                Provenance::Authored
            }
        };
        if let (Some(r), None) = (one, own) {
            let frozen = numbers.number(r.wire.id).is_some_and(|n| n.frozen);
            per.push((r.number.clone().map(Value::String), provenance_of(frozen)));
        }
        for c in conns.iter().filter(|c| one.is_none() || own == Some(**c)) {
            // A cable's core has no wire number (FR-NUM-019): its cable and core name it (`-1W1 BN`).
            let core = match q.connections().get(*c).map(|conn| conn.kind.clone()) {
                Some(ew_schema::ConnectionKind::Core(x)) => record_title(q, x.as_uuid(), None),
                // A bus line has no wire number either: its cable names it.
                Some(ew_schema::ConnectionKind::Bus(line)) => line.cable.map(|x| device_tag_text(q, x)),
                _ => None,
            };
            if let Some(core) = core {
                per.push((
                    Some(Value::String(core)),
                    Provenance::Derived {
                        via: text!("via-wire-numbering"),
                    },
                ));
                continue;
            }
            let wire = wires_of(q, *c).first().map(|(w, _)| *w);
            let number = wire.and_then(|w| numbers.number(w));
            let frozen = number.is_some_and(|n| n.frozen);
            any_frozen |= frozen;
            any_given |= number.is_some() && !frozen;
            per.push((
                number.map(|n| Value::String(n.label.clone())),
                provenance_of(frozen),
            ));
        }
        let (value, provenance) = merge(cx, &FieldType::Ident, per);
        // A wire's number is typed over in place (doc 08 §5.5); a number of its own can be given back.
        let mut actions = Vec::new();
        if any_frozen || any_given {
            actions.push(RowAction::Override);
        }
        if any_frozen {
            actions.push(RowAction::Unfreeze);
        }
        let mut built = derived(DerivedRow {
            kind: "connection",
            name: "number",
            label: text!("field-connection-derived-number").into(),
            partner: Some(("number", editable("number"), true)),
            category: Category::Identity,
            ty: FieldType::Ident,
            value,
            provenance,
            actions,
        });
        // While the pages print no numbers, that comes first, with Show wire numbers (doc 08 §5.6).
        let shown = q.get::<ew_derive::DrawingSettingsQ>(()).wire_numbers;
        built.row.note = match (shown, any_frozen, any_given) {
            (false, _, _) if any_frozen || any_given => {
                built.row.link = Some(super::RowLink {
                    label: text!("note-action-show-wire-numbers"),
                    actions: vec![("project.wire_numbers", serde_json::json!({ "on": true }))],
                });
                Some(text!("note-wire-number-hidden"))
            }
            (_, true, false) => Some(text!("note-wire-number-own")),
            (_, false, true) => Some(text!("note-wire-number-stays")),
            _ => None,
        };
        out.push(built);
        // The potential.
        let ends: Vec<Vec<EndpointKey>> = conns
            .iter()
            .map(|c| {
                q.connections()
                    .get(*c)
                    .map(|conn| {
                        [&conn.a, &conn.b]
                            .into_iter()
                            .filter_map(EndpointKey::of)
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        out.push(potential_row(q, cx, "connection", &ends));
        out.extend(bus_line_rows(q, cx, &conns));
        out
    }
}

/// The chip of a row of a wire's own values on a stretch several wires share (a star's feed arm, a chain's arm at a
/// clamp): no one wire's value shows there, and none is set there.
fn shared_stretch() -> crate::Text {
    text!("via-shared-stretch")
}

/// The one wire every connection of `conns` is a stretch of: a selection of a wire's stretches (the Connections table
/// selects a wire's every stretch, a trunk it shares with other wires included) reads as that wire; `None` for an
/// empty selection, one that spans several wires, or a lone stretch several wires share.
pub(crate) fn one_wire<'a>(
    records: &'a [ew_derive::WireRecord],
    conns: &[Id<Connection>],
) -> Option<&'a ew_derive::WireRecord> {
    if conns.is_empty() {
        return None;
    }
    let mut of = records
        .iter()
        .filter(|r| conns.iter().all(|c| r.wire.constituents.contains(c)));
    let one = of.next()?;
    of.next().is_none().then_some(one)
}

/// The wire whose own values a row shows and sets for connection `c` of the selection `conns` (doc 13 §2.3): the
/// selection's one wire ([`one_wire`]), else the one wire `c` stands for ([`wire_alone`]).
pub(crate) fn wire_of_selection<'a>(
    q: &Q,
    records: &'a [ew_derive::WireRecord],
    conns: &[Id<Connection>],
    c: Id<Connection>,
) -> Result<Option<&'a ew_derive::WireRecord>, ()> {
    match one_wire(records, conns) {
        Some(r) => Ok(Some(r)),
        None => wire_alone(q, records, c),
    }
}

/// The wire whose own values a row of connection `c` shows and sets (doc 13 §2.3): the one wire `c` stands for;
/// `Err(())` on a stretch several wires share; `Ok(None)` for a connection of no wire.
pub(crate) fn wire_alone<'a>(
    q: &Q,
    records: &'a [ew_derive::WireRecord],
    c: Id<Connection>,
) -> Result<Option<&'a ew_derive::WireRecord>, ()> {
    match wires_of(q, c).as_slice() {
        [] => Ok(None),
        [(wire, _)] => Ok(records.iter().find(|r| r.wire.id == *wire)),
        _ => Err(()),
    }
}

/// A wire's Length row (doc 13 §3.3, doc 12 §9): the length typed on it, in millimetres, with the chip "entered manually"
/// and Reset where the wire keeps it; a core's "cut with its cable -103W1"; a routed or stale length with how it is
/// made ([`length_note`]); else empty, with what gives it one. A length typed here goes where the Connections table
/// writes it, the wire's first own connection (`WireRecord::own`), through `Session::layout_edit`; on a stretch several
/// wires share, or for a wire that keeps no connection of its own, the row is read-only and says so.
fn length_row(q: &Q, cx: &SheetCx<'_>, conns: &[Id<Connection>]) -> Built {
    let records = q.get::<WireRecordSet>(());
    let mut per = Vec::new();
    let (mut can_edit, mut can_override, mut can_reset, mut shared) = (false, false, false, false);
    for c in conns {
        let record = match wire_of_selection(q, &records, conns, *c) {
            Err(()) => {
                shared = true;
                per.push((
                    None,
                    Provenance::Derived {
                        via: shared_stretch(),
                    },
                ));
                continue;
            }
            Ok(r) => r,
        };
        let Some(record) = record else {
            per.push((None, Provenance::Authored));
            continue;
        };
        if !ew_derive::text::length_can_be_typed(record) {
            shared = true;
        }
        let note = length_note(q, record);
        per.push(match record.length {
            WireLength::Typed(n) => {
                can_edit = true;
                if record.wire.override_sources.length.is_some()
                    && record.wire.override_sources.length == record.own().first().copied()
                {
                    can_reset = true;
                }
                (Some(Value::from(n.0)), Provenance::Overridden { note })
            }
            WireLength::WithCable(_) | WireLength::NotLaid(_) => (None, Provenance::Derived { via: note }),
            WireLength::Routed { length, .. } | WireLength::Stale { length, .. } => {
                can_override = true;
                (Some(Value::from(length.0)), Provenance::Derived { via: note })
            }
            WireLength::Missing => {
                can_override = true;
                (None, Provenance::Derived { via: note })
            }
        });
    }
    let (value, provenance) = merge(cx, &FieldType::Nm, per);
    let mut actions = Vec::new();
    if !shared {
        if can_edit {
            actions.push(RowAction::Edit);
        } else if can_override {
            actions.push(RowAction::Override);
        }
        if can_reset {
            actions.push(RowAction::Reset);
        }
    }
    // For one wire, the sentence that makes its number stands under the row.
    let note = one_wire(&records, conns).map(|r| length_note(q, r));
    let mut built = derived(DerivedRow {
        kind: "connection",
        name: "length",
        label: text!("field-word-length").into(),
        partner: (!shared).then(|| {
            (
                "derived.length",
                EditRoute::Command {
                    command: SetFields::NAME.to_owned(),
                },
                false,
            )
        }),
        category: Category::Electrical,
        ty: FieldType::Nm,
        value,
        provenance,
        actions,
    });
    built.row.note = note;
    built
}

/// A wire's From end and To end (doc 13 §4.5), each a treatment row and a part row under its own heading: the treatment
/// (`ferrule`, `twin_ferrule`, `ring_lug`, `bare`) with the chip "set by hand" and Reset, else the rule's, unverified,
/// and what it assumed (a connector's contact, an end the table cannot decide and an end made outside the project have
/// none of the four); the part with "set by hand" and Reset, else the workshop stock's. The selected connections must be
/// of one wire: a row then sets that wire's end by hand from any of them, through `Session::layout_edit`, on the wire's
/// own connection that holds it (`EndRecord::hand_at`). On a stretch several wires share the rows are read-only and say
/// so, and so are those of a wire that is not laid, whose ends nobody makes.
fn end_rows(q: &Q, cx: &SheetCx<'_>, conns: &[Id<Connection>]) -> Vec<Built> {
    let records = q.get::<WireRecordSet>(());
    let shared = conns
        .iter()
        .any(|c| wire_of_selection(q, &records, conns, *c).is_err());
    let wire_of = |c: &Id<Connection>| wire_of_selection(q, &records, conns, *c).ok().flatten();
    let mut wires: Vec<Id<Connection>> = conns
        .iter()
        .filter_map(|c| wire_of(c).map(|r| r.wire.id))
        .collect();
    wires.dedup();
    let one_wire = wires.len() == 1 && conns.iter().all(|c| wire_of(c).is_some());
    let unlaid = conns.iter().any(|c| wire_of(c).is_some_and(|r| !r.laid()));
    let mut out = Vec::new();
    for (i, category, names) in [
        (
            0,
            Category::FromEnd,
            [
                ("from_end", text!("field-connection-derived-from-end")),
                ("from_part", text!("field-connection-derived-from-part")),
                ("from_marker", text!("field-connection-derived-from-marker")),
            ],
        ),
        (
            1,
            Category::ToEnd,
            [
                ("to_end", text!("field-connection-derived-to-end")),
                ("to_part", text!("field-connection-derived-to-part")),
                ("to_marker", text!("field-connection-derived-to-marker")),
            ],
        ),
    ] {
        let (mut ends, mut parts, mut markers) = (Vec::new(), Vec::new(), Vec::new());
        let (mut by_hand_end, mut by_hand_part, mut by_hand_marker, mut holder) =
            (false, false, false, false);
        for c in conns {
            let Some(record) = wire_of(c) else {
                let p = if shared {
                    Provenance::Derived {
                        via: shared_stretch(),
                    }
                } else {
                    Provenance::Authored
                };
                ends.push((None, p.clone()));
                parts.push((None, p.clone()));
                markers.push((None, p));
                continue;
            };
            let end_marker = &record.ends[i];
            // An end of a wire that is not laid: nobody makes it, marks it or takes a part for it.
            if let WireLength::NotLaid(device) = record.length {
                let p = Provenance::Derived {
                    via: text!("via-not-made", device_tag_text(q, device)),
                };
                holder |= end_marker.hand_at.is_some();
                ends.push((None, p.clone()));
                parts.push((None, p.clone()));
                markers.push((None, p));
                continue;
            }
            by_hand_marker |= end_marker.marked_by == ew_derive::MarkedBy::Hand;
            markers.push((
                ew_derive::marker_to_edit(q, end_marker).map(Value::from),
                match end_marker.marked_by {
                    ew_derive::MarkedBy::Hand => Provenance::Overridden {
                        note: text!("via-set-by-hand"),
                    },
                    ew_derive::MarkedBy::Setting => Provenance::Derived {
                        via: text!("via-workshop-marking"),
                    },
                },
            ));
            let end = &record.ends[i];
            holder |= end.hand_at.is_some();
            let word = match end.treatment {
                EndTreatment::Ferrule { .. } => Some("ferrule"),
                EndTreatment::TwinFerrule { .. } => Some("twin_ferrule"),
                EndTreatment::RingLug => Some("ring_lug"),
                EndTreatment::Bare => Some("bare"),
                EndTreatment::Connector | EndTreatment::External | EndTreatment::Unknown { .. } => None,
            };
            let set_by_hand = || Provenance::Overridden {
                note: text!("via-set-by-hand"),
            };
            let hand_end = end.treated_by == TreatedBy::Hand;
            by_hand_end |= hand_end;
            by_hand_part |= end.part_by_hand;
            ends.push((
                word.map(Value::from),
                match end.treated_by {
                    TreatedBy::Hand => set_by_hand(),
                    TreatedBy::Rule { row, assumed } => Provenance::Derived {
                        via: rule_words(row, assumed.class, assumed.clamp),
                    },
                    TreatedBy::Outside => Provenance::Derived {
                        via: text!("via-made-outside"),
                    },
                    TreatedBy::Maker => Provenance::Derived {
                        via: text!("via-made-by-maker"),
                    },
                },
            ));
            let part = end.part.map(|p| serde_json::json!({ "copy": p.to_string() }));
            parts.push((
                part,
                if end.part_by_hand {
                    set_by_hand()
                } else {
                    Provenance::Derived {
                        via: text!("via-workshop-stock"),
                    }
                },
            ));
        }
        let treatment = FieldType::Optional(Box::new(FieldType::Enum {
            options: ["ferrule", "twin_ferrule", "ring_lug", "bare"]
                .map(str::to_owned)
                .to_vec(),
        }));
        let part = FieldType::Optional(Box::new(FieldType::Link { kind: "part".into() }));
        let editable = one_wire && holder && !unlaid;
        let [
            (end_name, end_label),
            (part_name, part_label),
            (marker_name, marker_label),
        ] = names;
        for ((name, label), ty, per, by_hand) in [
            ((end_name, end_label), treatment, ends, by_hand_end),
            ((part_name, part_label), part, parts, by_hand_part),
            (
                (marker_name, marker_label),
                FieldType::Optional(Box::new(FieldType::Text)),
                markers,
                by_hand_marker,
            ),
        ] {
            let (value, provenance) = merge(cx, &ty, per);
            let mut actions = Vec::new();
            if !shared && !unlaid {
                actions.push(RowAction::Edit);
            }
            if by_hand && !shared {
                actions.push(RowAction::Reset);
            }
            let path = format!("derived.{name}");
            out.push(derived(DerivedRow {
                kind: "connection",
                name,
                label: label.into(),
                partner: editable.then(|| {
                    (
                        path.as_str(),
                        EditRoute::Command {
                            command: SetFields::NAME.to_owned(),
                        },
                        false,
                    )
                }),
                category,
                ty,
                value,
                provenance,
                actions,
            }));
        }
    }
    out
}

/// The chip of an end the rule table's row `row` decided (doc 13 §4.2): "rule", "(unverified)" while the row's own flag
/// (`TreatmentRule::verified`) says no panel builder has confirmed it, and what it assumed: the wire fine-stranded
/// (`class`), the clamp's kind (`clamp`).
fn rule_words(row: u8, class: bool, clamp: bool) -> crate::Text {
    let verified = ew_derive::TREATMENT_RULES
        .iter()
        .any(|r| r.row == row && r.verified);
    match (verified, class, clamp) {
        (false, true, true) => text!("via-rule-assumed-both"),
        (false, true, false) => text!("via-rule-assumed-class"),
        (false, false, true) => text!("via-rule-assumed-clamp"),
        (false, false, false) => text!("via-rule-unverified"),
        (true, true, true) => text!("via-rule-verified-assumed-both"),
        (true, true, false) => text!("via-rule-verified-assumed-class"),
        (true, false, true) => text!("via-rule-verified-assumed-clamp"),
        (true, false, false) => text!("via-rule-verified"),
    }
}

/// Where the end `end` (0 the From end, 1 the To end) of the wire of connection `c` is set by hand
/// (`EndRecord::hand_at`): the wire's own connection that holds it, whether in `end_a`, and what it holds now.
pub(crate) fn end_holder(
    q: &Q,
    selection: &[Id<Connection>],
    c: Id<Connection>,
    end: usize,
) -> Option<(Id<Connection>, bool, Option<ew_schema::EndOverride>)> {
    let records = q.get::<WireRecordSet>(());
    let (holder, at_a) = wire_of_selection(q, &records, selection, c)
        .ok()
        .flatten()?
        .ends
        .get(end)?
        .hand_at?;
    let o = &q.connections().get(holder)?.overrides;
    Some((holder, at_a, if at_a { o.end_a.clone() } else { o.end_b.clone() }))
}

/// The project's row of the rating of the protection before its supply.
const SUPPLY_RATING_ROW: &str = "project/supply.origin.upstream_rating";

/// The row that holds the source of the wire property `name` (`csa`, `colour`, `shielded`): the same
/// property of the connection that holds the override, of the cable's core or of the potential definition; else the
/// project's profile or wire default, where a profile is chosen when the value is the built-in default.
fn source_link(q: &Q, source: &PropSource, name: &str) -> SourceLink {
    let project = |row: &str| SourceLink::Project {
        row: format!("project/settings.{row}"),
    };
    let profile = if name == "colour" {
        "colour_profile"
    } else {
        "size_profile"
    };
    match source {
        PropSource::Override(at) => SourceLink::Record {
            id: at.as_uuid(),
            row: format!("connection/derived.{name}"),
        },
        // A core's value is its cable's: the cable's Parts row, whose part gives the cores.
        PropSource::Conductor(c) => match q.conductors().get(*c) {
            Some(core) => SourceLink::Record {
                id: core.cable.as_uuid(),
                row: CABLE_SOURCE_ROW.to_owned(),
            },
            None => SourceLink::Record {
                id: c.as_uuid(),
                row: format!("conductor/{name}"),
            },
        },
        PropSource::PotentialDef(d) => SourceLink::Record {
            id: d.as_uuid(),
            row: match name {
                "shielded" | "twisted" => format!("potential_def/props.flags.{name}"),
                _ => format!("potential_def/props.{name}"),
            },
        },
        PropSource::ColourRow { .. } => project("colour_profile"),
        // A size from the rating of what protects the wire: the device's Parts row, whose part gives the rating or
        // the output current, or the project's supply, which states its own.
        PropSource::SizeRow {
            rule: ew_derive::SizeRule::Rating(rating),
            ..
        } => match rating.by {
            ew_derive::Protector::Device(device)
            | ew_derive::Protector::Supply(ew_derive::WireSupply::Device(device)) => SourceLink::Record {
                id: device.as_uuid(),
                row: CABLE_SOURCE_ROW.to_owned(),
            },
            // Any other infeed states nothing, so no size is of it.
            ew_derive::Protector::Supply(_) => SourceLink::Project {
                row: SUPPLY_RATING_ROW.to_owned(),
            },
        },
        PropSource::SizeRow { .. } => project("size_profile"),
        PropSource::BuiltIn { .. } => project(profile),
    }
}

/// A wire's Way row (doc 12 §12.5): the ducts its stored way runs along and "door" where it crosses into one ("Duct 1,
/// door"), "direct" from pin to pin, with the chip "routed" or "stale", and Show on its cabinet's page; for the
/// connections of one wire (the Connections table selects a wire's every stretch, a trunk it shares included), none
/// for connections of several wires or of no wire, or of a wire without a stored way.
fn way_row(q: &Q, conns: &[Id<Connection>]) -> Option<Built> {
    let records = q.get::<WireRecordSet>(());
    let r = one_wire(&records, conns)?;
    let way = ew_derive::layout::stored_way(q, &r.wire)?;
    let text = ew_derive::text::way_words(q, &way.way);
    // Show on 902: the cabinet's panel page, with the wire selected, which shows its way there.
    let folio = ew_derive::layout::cabinet_page(q, way.space)
        .and_then(|p| q.pages().get(p).map(|p| ew_derive::folio_label(p)));
    let link = folio.map(|folio| super::RowLink {
        label: ew_derive::text!("way-show-on", folio.clone()),
        actions: vec![
            ("page.goto", serde_json::json!({ "folio": folio })),
            ("select.set", serde_json::json!({ "ids": [r.wire.id.as_uuid()] })),
        ],
    });
    let mut built = derived(DerivedRow {
        kind: "connection",
        name: "way",
        label: text!("field-connection-derived-way").into(),
        partner: None,
        category: Category::Electrical,
        ty: FieldType::Text,
        value: RowValue::One {
            json: Value::String(text.clone()),
            text,
        },
        provenance: Provenance::Derived {
            // A typed length is not out of date; its wire's old way is, until Route has run.
            via: match (r.length, ew_derive::layout::route_status(q, &r.wire)) {
                (WireLength::Typed(_), ew_derive::layout::RouteStatus::Stale { .. }) => {
                    ew_derive::text::LengthFrom::Stale.text()
                }
                _ => ew_derive::text::wire_length_source(&r.length),
            },
        },
        actions: Vec::new(),
    });
    built.row.link = link;
    built.row.note = Some(ew_derive::text::way_line(q, &way, &r.wire));
    Some(built)
}

/// What a wire without a length says of itself.
fn no_length(r: &ew_derive::WireRecord) -> crate::Text {
    if ew_derive::text::length_can_be_typed(r) {
        ew_derive::text!("length-none")
    } else {
        ew_derive::text!("length-none-shared")
    }
}

/// The chip of a wire's Length row (doc 12 §9): how its length is made, in the words of the derivation, in English.
/// A typed length says what Route gives where it laid the wire; a missing one of a cabinet's wire what Route does or
/// why it finds no way, naming the cabinet's page. A way over the front of a device says so.
fn length_note(q: &Q, r: &ew_derive::WireRecord) -> crate::Text {
    use ew_derive::layout::{
        CabinetWire, Planned, RouteScope, RouteStatus, cabinet_page, over_front, plan_routes, route_status,
        routed_length, space_of_wire, stored_way,
    };
    match r.length {
        // A way that no longer holds gives no length: a typed one ends it.
        WireLength::Typed(_) => match route_status(q, &r.wire) {
            RouteStatus::Holds { run, door } => ew_derive::text!(
                "length-typed-routed",
                ew_l10n::TextArg::Measured(format!(
                    "{} mm",
                    ew_derive::mm_exact(i128::from(routed_length(q, run, door).0))
                ))
            ),
            RouteStatus::Stale { .. } | RouteStatus::None => ew_derive::text!("length-typed-by-hand"),
        },
        WireLength::WithCable(cable) => ew_derive::text!("length-with-cable", device_tag_text(q, cable)),
        WireLength::NotLaid(_) => ew_derive::text::wire_length_from(q, r, &|d, _| device_tag_text(q, d)),
        WireLength::Routed { .. } | WireLength::Stale { .. } => {
            let words = ew_derive::text::length_words(q, r.length).unwrap_or_else(|| no_length(r));
            let holds = matches!(r.length, WireLength::Routed { .. });
            match stored_way(q, &r.wire) {
                Some(way) if holds && over_front(q, &way) => ew_derive::text!("length-over-front", words),
                _ => words,
            }
        }
        WireLength::Missing => match space_of_wire(q, r) {
            Some((space, CabinetWire::Routed)) => {
                let plan = plan_routes(q, space, &RouteScope::Wires([r.wire.id].into_iter().collect()));
                let page =
                    cabinet_page(q, space).and_then(|p| q.pages().get(p).map(|p| ew_derive::folio_label(p)));
                match (plan.wires.first().map(|w| &w.planned), page) {
                    (Some(Planned::NoWay(why)), _) => {
                        ew_derive::text!("length-no-way", ew_derive::text::no_way(q, *why, r))
                    }
                    (_, Some(page)) if ew_derive::text::length_can_be_typed(r) => {
                        ew_derive::text!("length-no-way-yet", page)
                    }
                    (_, Some(page)) => ew_derive::text!("length-no-way-yet-shared", page),
                    (_, None) => no_length(r),
                }
            }
            _ => no_length(r),
        },
    }
}

/// The chip text of a wire property's source below level 7, in the words of the derivation's `prop-via-*` texts (the
/// SQL view's form of the same fact is `prop-source-*`, beside them), in English.
pub(super) fn prop_via(
    q: &Q,
    source: &PropSource,
    potential: &str,
    class: Option<&ew_schema::CircuitClass>,
) -> crate::Text {
    let src = q.project().languages.as_ref().map(|l| l.source.to_string());
    match source {
        PropSource::Conductor(c) => {
            let core = q.conductors().get(*c);
            let cable = core.map(|k| device_tag_text(q, k.cable)).unwrap_or_default();
            let core_id = core
                .and_then(|k| serde_json::to_value(&k.core).ok())
                .map(|v| ml_text(&v, src.as_deref()))
                .unwrap_or_default();
            ew_derive::text!("prop-via-core", cable, core_id)
        }
        PropSource::PotentialDef(d) => {
            let name = q
                .potential_defs()
                .get(*d)
                .map(|x| x.name.as_str().to_owned())
                .unwrap_or_default();
            ew_derive::text!("prop-via-potential", name)
        }
        PropSource::ColourRow { profile, .. } => ew_derive::text!(
            "prop-via-colour-profile",
            potential,
            profile_name(q, "colour_profile", profile, src.as_deref())
        ),
        PropSource::SizeRow {
            rule: ew_derive::SizeRule::Rating(rating),
            ..
        } => {
            use ew_derive::Reach;
            let (by, amps) = (
                rating.by.words(q),
                ew_l10n::TextArg::Measured(rating.current.to_string()),
            );
            let basis = ew_l10n::TextArg::Ml(ew_derive::current_table_basis_text());
            match rating.reach {
                Reach::Behind => ew_derive::text!("prop-via-rating", potential, by, amps, basis),
                Reach::Through => ew_derive::text!("prop-via-rating-through", potential, by, amps, basis),
                Reach::Return => ew_derive::text!("prop-via-rating-return", potential, by, amps, basis),
                Reach::Returns => ew_derive::text!("prop-via-rating-returns", potential, by, amps, basis),
            }
        }
        PropSource::SizeRow {
            profile,
            class: row_class,
            ..
        } => ew_derive::text!(
            "prop-via-size-profile",
            potential,
            profile_name(q, "size_profile", profile, src.as_deref()),
            ew_derive::text::circuit_class(class.unwrap_or(row_class))
        ),
        PropSource::BuiltIn { .. } => ew_derive::text!("prop-via-built-in"),
        PropSource::Override(_) => ew_derive::text!("prop-via-override"),
    }
}

#[cfg(test)]
mod tests {
    use super::rule_words;

    /// A rule's chip says "unverified" exactly when its row of the table says so.
    #[test]
    fn a_rule_says_unverified_from_its_own_flag() {
        for r in &ew_derive::TREATMENT_RULES {
            for (class, clamp) in [(false, false), (true, false), (false, true), (true, true)] {
                let words = rule_words(r.row, class, clamp).english();
                assert_eq!(
                    words.contains("(unverified)"),
                    !r.verified,
                    "row {}: {words}",
                    r.row
                );
                assert!(words.starts_with("rule"), "{words}");
            }
        }
        // A row the table does not have is not confirmed.
        assert_eq!(rule_words(u8::MAX, false, false).english(), "rule (unverified)");
    }
}
