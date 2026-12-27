// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid rows of the property sheet (doc 11 §7): a fluid line's derived rows, a source's medium, a fluid
//! device's ports and media, and the session's fluid sources and media in words.
//!
//! Not here: the fluid navigators (`output/navigators/fluid.rs`); the bus rows (`bus_rows.rs`).

use std::collections::BTreeSet;

use ew_derive::{Q, cp_label};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{Connection, Device, Function, Kind, NumberSpec};
use serde_json::Value;

use super::DerivedRow;
use super::context::SheetCx;
use super::sections::{Built, derived, merge, row_value};
use super::{Provenance, RowAction, RowValue, SourceLink, device_tag_text, rep_location};
use crate::Session;
use crate::commands::{Command as _, DefineMedium, EditMedium, HintCp, MediumParam};
use crate::output::fields::{Category, EditRoute, FieldType};

/// The Function text row of devices without a text of their own that have one from another device shows it, inherited
/// from that device, and as varying where the texts of several devices differ, their own ones among them; typing into it
/// gives them their own, and emptying it brings the other's back. A mounted cylinder sensor has its actuator's text and
/// its position ("Clamp 1 retracted", doc 11 §3.4 rule 10); a valve the text of the cylinder it drives, which its output
/// prints in the lists (doc 10 §3.4).
pub(super) fn followed_function_text(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], built: &mut [Built]) {
    let Some(b) = (built.iter_mut()).find(|b| b.row.key == "device/function_text") else {
        return;
    };
    let mut from = BTreeSet::new();
    let mut texts: Vec<Option<Value>> = Vec::new();
    for device in targets.iter().map(|t| Id::<Device>::from_uuid(*t)) {
        let own = (q.devices().get(device))
            .map(|d| d.function_text.clone())
            .unwrap_or_default();
        let text = if own.is_empty() {
            let followed = match ew_derive::mount_of(q, device) {
                Some(mount) => Some((ew_derive::auto_function_text(q, device), mount.actuator)),
                None => ew_derive::driven_text(q, device),
            };
            followed.filter(|(text, _)| !text.is_empty()).map(|(text, of)| {
                from.insert(of);
                text
            })
        } else {
            Some(own)
        };
        texts.push(text.and_then(|t| serde_json::to_value(&t).ok()));
    }
    if from.is_empty() {
        return;
    }
    let texts: Vec<Option<&Value>> = texts.iter().map(Option::as_ref).collect();
    b.row.value = row_value(cx, &b.row.ty, &texts);
    // One text reads as the lists print it, without the count of its languages: nobody typed it here.
    if let RowValue::One { json, text } = &mut b.row.value {
        *text = super::ml_text(json, cx.source.as_deref());
    }
    b.row.provenance = match b.row.value {
        RowValue::Varies { count, .. } => Provenance::Varies { count },
        _ => Provenance::Inherited {
            from: crate::Text::bare(
                (from.into_iter().map(|d| ew_derive::short_tag(q, d)))
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
        },
    };
}

/// A fluid line's derived rows (doc 11 §7): **Tube number**, the wire's number row for a tube;
/// **Medium**, the medium its net carries, with where it is defined, chosen among the project's media (one
/// `fluid.medium.define` at the line's end through [`Session::layout_edit`]); **Tube**, its effective tube
/// specification (`6×4 mm PU`) with the source of its values (the project's default tube, its medium's, its tube part's,
/// its own override; doc 11 §5.4), read-only.
pub(super) fn fluid_line_rows(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Vec<Built> {
    use ew_derive::{TubePropsOf, TubeSource};
    use ew_schema::Medium;
    let media = q.table::<Medium>();
    let name = |m: Id<Medium>| {
        media
            .get(m)
            .map(|m| ew_derive::printed_text(q, &m.name).to_owned())
            .unwrap_or_default()
    };
    let mut medium_per = Vec::new();
    let mut tube_per = Vec::new();
    for t in targets {
        let id: Id<Connection> = Id::from_uuid(*t);
        let props = q.get::<TubePropsOf>(id);
        // What the line carries and where it is defined: a definition in its own net, else the valves carry it there.
        let end = q.connections().get(id).and_then(|c| EndpointKey::of(&c.a));
        let carried = Carried::at(q, end, text!("via-no-medium"));
        let provenance = Provenance::Derived {
            via: carried.via.clone(),
        };
        medium_per.push((carried, provenance));
        // The effective tube and the source of its size and material.
        let size = props.size_text();
        let text = [
            (!size.is_empty()).then(|| ew_derive::printed_measure(q, format!("{size} mm"))),
            props.material.as_ref().map(|m| m.value.code().to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let mut sources: Vec<crate::Text> = Vec::new();
        for s in [
            &props.od.as_ref().map(|v| &v.source),
            &props.id.as_ref().map(|v| &v.source),
            &props.material.as_ref().map(|v| &v.source),
        ]
        .into_iter()
        .flatten()
        {
            let words = match s {
                TubeSource::Project => text!("via-project-default-tube"),
                TubeSource::Medium(m) => text!("via-medium", name(*m)),
                TubeSource::Part(p) => text!(
                    "via-tube-part",
                    q.parts()
                        .get(*p)
                        .map(|c| c.item.part_number.as_str().to_owned())
                        .unwrap_or_default()
                ),
                TubeSource::Override => text!("via-override"),
            };
            if !sources.contains(&words) {
                sources.push(words);
            }
        }
        let provenance = Provenance::Derived {
            via: super::via_joined(sources).unwrap_or_else(|| text!("via-no-tube-spec")),
        };
        tube_per.push(((!text.is_empty()).then_some(Value::String(text)), provenance));
    }
    // Tubes of one medium defined at different ports read as that medium with each place it is defined at, not as
    // "varies" (the re-test: two tubes set at once read "varies (2)").
    let mut vias: Vec<crate::Text> = Vec::new();
    for (_, p) in &medium_per {
        if let Provenance::Derived { via } = p
            && !vias.contains(via)
        {
            vias.push(via.clone());
        }
    }
    if vias.len() > 1
        && medium_per.windows(2).all(|w| w[0].0.medium == w[1].0.medium)
        && let Some(via) = super::via_joined(vias)
    {
        for (_, p) in &mut medium_per {
            *p = Provenance::Derived { via: via.clone() };
        }
    }
    let medium = medium_row(q, cx, "connection", medium_per);
    let (tube_value, tube_provenance) = merge(cx, &FieldType::Text, tube_per);
    let tube = derived(DerivedRow {
        kind: "connection",
        name: "tube",
        label: text!("field-word-tube").into(),
        partner: None,
        category: Category::Part,
        ty: FieldType::Text,
        value: tube_value,
        provenance: tube_provenance,
        actions: Vec::new(),
    });
    vec![number_row(q, cx, targets), medium, tube]
}

/// What a joint is called (doc 11 §2.8 rule 10): "Screwed in" or "Pushed in", and "-201X2 in port 3 of -201K1", the
/// port that goes in named where its device has more than one ("-201R1 port 2 in port A of -201M1"); `None` for a tube
/// and for every other line.
pub(crate) fn mounted_words(q: &Q, c: &Connection) -> Option<(crate::Text, crate::Text)> {
    let j = ew_derive::port_mounted(q, c)?;
    let device = ew_derive::port_device(q, j.end)?;
    let tag = |d: Option<Id<ew_schema::Device>>| d.map_or_else(String::new, |d| ew_derive::short_tag(q, d));
    let (goes, port) = (tag(Some(device)), ew_derive::port_name(q, j.port));
    let on = tag(ew_derive::port_device(q, j.port));
    let ports = (q.idx().functions_of_device(device))
        .map(|f| {
            let cps = q.get::<ew_derive::FunctionCps>(f);
            cps.iter().filter(|c| ew_derive::is_fluid(&c.discipline)).count()
        })
        .sum::<usize>();
    let head = if j.pushed {
        text!("line-pushed-in")
    } else {
        text!("line-screwed-in")
    };
    Some((
        head,
        if ports > 1 {
            text!(
                "line-joint-port-where",
                goes,
                ew_derive::port_name(q, j.end),
                port,
                on
            )
        } else {
            text!("line-screwed-in-where", goes, port, on)
        },
    ))
}

/// A tube's number, in the wire's number row (doc 08 §5.6), the same on each of its lines ([`ew_derive::tube_tag`]);
/// a number typed there is the tube's own, with the chip `frozen` and the note that says how to give it back.
fn number_row(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid]) -> Built {
    let mut own = 0;
    let mut per = Vec::new();
    for t in targets {
        let id = Id::from_uuid(*t);
        let Some(line) = ew_derive::tube_number_line(q, id) else {
            continue;
        };
        let tag = Some(ew_derive::tube_tag(q, id)).filter(|t| !t.is_empty());
        let provenance = if matches!(line.number, NumberSpec::Frozen(_)) {
            own += 1;
            Provenance::Frozen {
                note: text!("via-frozen"),
            }
        } else {
            Provenance::Authored
        };
        per.push((tag.map(Value::String), provenance));
    }
    let (value, provenance) = merge(cx, &FieldType::Ident, per);
    let mut actions = vec![RowAction::Override];
    if own > 0 {
        actions.push(RowAction::Unfreeze);
    }
    let mut built = derived(DerivedRow {
        kind: "connection",
        name: "number",
        label: text!("field-connection-tube-number").into(),
        partner: Some(("number", Session::editable(Kind::Connection, "number"), true)),
        category: Category::Identity,
        ty: FieldType::Ident,
        value,
        provenance,
        actions,
    });
    built.row.note = (own > 0 && own == targets.len()).then(|| text!("note-tube-number-own"));
    // A joint has no tube to number: the row says so, and what makes it one.
    let lines = q.connections();
    let mounted =
        |t: &Uuid| (lines.get(Id::from_uuid(*t))).is_some_and(|c| ew_derive::port_mounted(q, c).is_some());
    if built.row.value == RowValue::Absent && targets.iter().all(mounted) {
        let words = text!("line-screwed-in-no-number");
        built.row.value = RowValue::One {
            json: Value::Null,
            text: words.english(),
        };
        built.row.words = vec![words];
    }
    built
}

/// A fluid line's **Tube length** that is not typed shows its tube's estimate (doc 11 §7, §2.4 rule 5): the length of
/// the project's estimate for the locations of its ends, derived, its chip naming the two locations ("estimate", "+CAB →
/// +FLD, Fluid settings…"); a length typed there replaces it, and clearing it brings it back. Its value stays null (no
/// line stores it), so the estimate's own length typed is a change that stores it. Lines of different estimates keep the
/// row empty.
pub(super) fn tube_length_estimate(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], built: &mut [Built]) {
    use ew_derive::{TubeLength, TubeRows};
    let key = format!("connection/{}", crate::output::fields::TUBE_LENGTH);
    let Some(b) = built
        .iter_mut()
        .find(|b| b.row.key == key && b.row.value == RowValue::Absent)
    else {
        return;
    };
    let rows = q.get::<TubeRows>(());
    let mut estimate = None;
    for t in targets {
        let id: Id<Connection> = Id::from_uuid(*t);
        let length = rows
            .iter()
            .find(|r| r.constituents.contains(&id))
            .map(|r| r.length);
        let Some(TubeLength::Estimate { length, row }) = length else {
            return;
        };
        if estimate.is_some_and(|e| e != (length, row)) {
            return;
        }
        estimate = Some((length, row));
    }
    let Some((length, row)) = estimate else {
        return;
    };
    let Some(e) = q.project().settings.fluid.estimates.get(row) else {
        return;
    };
    let place = |n| ew_derive::layout::location_text(q, n);
    b.row.value = RowValue::One {
        text: crate::output::fields::format_with(cx, &b.row.ty, &Value::from(length.0)),
        json: Value::Null,
    };
    b.row.provenance = Provenance::Derived {
        via: text!("via-tube-estimate", place(e.a), place(e.b)),
    };
}

/// The fluid port of a source device, by what it is (a source drawn in the symbol editor or made in the part
/// editor is one too, whatever its category): a device whose only fluid port is a supply or plain port (no consumer's,
/// no sensing port), on a function that is no interruption point; `None` for any other device.
pub(crate) fn source_port(q: &Q, device: Id<Device>) -> Option<(Id<ew_schema::Function>, u16)> {
    use ew_schema::{ContactKind, FluidPortRole};
    let (functions, fndefs) = (q.functions(), q.fndefs());
    let mut ports = q.idx().functions_of_device(device).flat_map(|f| {
        let ip = functions
            .get(f)
            .and_then(|x| fndefs.get(x.def))
            .is_some_and(|d| d.item.contact_kind == ContactKind::Terminal);
        q.get::<ew_derive::FunctionCps>(f)
            .iter()
            .filter(|c| ew_derive::is_fluid(&c.discipline))
            .map(|c| (f, c.idx, ip, c.port_role.clone()))
            .collect::<Vec<_>>()
    });
    let (f, idx, ip, role) = ports.next()?;
    let plain = matches!(role, None | Some(FluidPortRole::Generic | FluidPortRole::Supply1));
    (ports.next().is_none() && plain && !ip).then_some((f, idx))
}

/// What a port or a line's end carries ([`ew_derive::effective_at`]) with where it comes from.
struct Carried {
    medium: ew_derive::Effective,
    /// The connection point of the medium definition in its net; `None`: it is carried there through the valves, or
    /// there is none.
    def: Option<ew_derive::CpRef>,
    /// The words of its chip: where the medium is defined, what a mix is made of, or `none` while nothing reaches it.
    via: crate::Text,
}

impl Carried {
    fn at(q: &Q, at: Option<EndpointKey>, none: crate::Text) -> Carried {
        use ew_derive::{Effective, MediumZones, node_net};
        let net = at.and_then(|at| node_net(q, at));
        let zones = q.get::<MediumZones>(());
        let medium = net.map_or(Effective::None, |n| zones.effective(n));
        let def = q
            .table::<ew_schema::MediumDef>()
            .iter()
            .map(|(_, d)| d)
            .find(|d| net.is_some() && EndpointKey::of(&d.at).and_then(|k| node_net(q, k)) == net)
            .and_then(|d| EndpointKey::of(&d.at).and_then(ew_derive::CpRef::of));
        let via = match (&medium, def) {
            (Effective::None, _) => none,
            (Effective::Mixed, _) => {
                let keys: BTreeSet<_> = net
                    .into_iter()
                    .flat_map(|n| zones.keys(n))
                    .map(|(k, _)| k)
                    .collect();
                let live = keys.into_iter().filter(|k| !k.is_exhaust()).map(|k| k.words(q));
                text!(
                    "via-media-mixed",
                    super::via_joined(live).unwrap_or_else(|| crate::Text::bare(""))
                )
            }
            (Effective::One(_), Some(at)) => text!("via-medium-definition-at", cp_label(q, at)),
            (Effective::One(_), None) => text!("via-through-valves"),
        };
        Carried { medium, def, via }
    }
}

/// The project media whose rows the sheet of a fluid line or of source devices ([`source_port`]) shows: what the line,
/// or a source's port, carries comes from them.
pub(super) fn media_of<'a>(
    q: &Q,
    line: Option<Uuid>,
    devices: impl Iterator<Item = &'a Uuid>,
) -> BTreeSet<Uuid> {
    let line = line
        .and_then(|l| q.connections().get(Id::from_uuid(l)))
        .filter(|c| matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)))
        .and_then(|c| EndpointKey::of(&c.a));
    let sources = devices
        .filter_map(|d| source_port(q, Id::from_uuid(*d)))
        .map(|(f, idx)| EndpointKey::Cp(f, idx));
    (line.into_iter().chain(sources))
        .filter_map(|at| match ew_derive::effective_at(q, at) {
            ew_derive::Effective::One(k) => Some(k.root().as_uuid()),
            _ => None,
        })
        .collect()
}

/// The places where project medium `medium` is given ([`ew_schema::MediumDef`]): the device's tag, else the connection
/// point's label, with the net it is given to; in the natural order of the tags, each once.
fn medium_places(q: &Q, medium: Id<ew_schema::Medium>) -> Vec<(String, ew_derive::NetId)> {
    let mut out: Vec<(String, ew_derive::NetId)> = (q.table::<ew_schema::MediumDef>().iter())
        .filter(|(_, d)| d.medium == medium)
        .filter_map(|(_, d)| {
            let at = EndpointKey::of(&d.at)?;
            let net = ew_derive::node_net(q, at)?;
            let cp = ew_derive::CpRef::of(at)?;
            let device = q.functions().get(cp.function)?.device;
            Some((
                device.map_or_else(|| cp_label(q, cp), |d| device_tag_text(q, d)),
                net,
            ))
        })
        .collect();
    out.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
    out.dedup();
    out
}

/// `tags` in a sentence, the last after "and".
fn and_tags(tags: impl IntoIterator<Item = String>) -> crate::TextArg {
    let items = tags.into_iter().map(crate::TextArg::Plain).collect();
    crate::TextArg::List(ew_l10n::List::new(
        items,
        ew_derive::text!("part-fields-between"),
        ew_derive::text!("part-fields-and"),
    ))
}

/// `name` with the next free number, for a medium made after the one of that name ("Compressed air 2", after it 3): one
/// number in every language of the name, with which no medium of the project has it in any of them.
fn next_medium_name(q: &Q, name: &ew_mltext::MlText) -> ew_mltext::MlText {
    fn texts(name: &ew_mltext::MlText) -> impl Iterator<Item = &str> {
        let own = name.languages().filter_map(|l| name.get(l));
        name.as_neutral().into_iter().chain(own)
    }
    fn split(name: &str) -> (&str, u32) {
        let numbered = name.rsplit_once(' ');
        let numbered = numbered.and_then(|(base, n)| Some((base, n.parse().ok()?)));
        numbered.unwrap_or((name, 1))
    }
    let media = q.table::<ew_schema::Medium>();
    let taken: BTreeSet<&str> = media.iter().flat_map(|(_, m)| texts(&m.name)).collect();
    let after = texts(name).map(|t| split(t).1).max().unwrap_or(1);
    (after.saturating_add(1)..)
        .map(|n| ew_derive::map_ml(name, |t| format!("{} {n}", split(t).0)))
        .find(|m| !texts(m).any(|t| taken.contains(t)))
        .unwrap_or_else(|| name.clone())
}

/// The Pressure row of a medium that several supplies give says where else its pressure changes, and on the sheet of
/// one of these supplies (`device`) it offers that supply a medium of its own (doc 11 §7). A tube, or a silencer at the
/// end of one, only passes the medium on: its row names every supply.
pub(super) fn say_shared_medium(q: &Q, row: &mut super::PropRow, medium: Uuid, device: Option<Uuid>) {
    let places = medium_places(q, Id::from_uuid(medium));
    let own = device.map(Id::from_uuid).and_then(|d| {
        let (f, idx) = source_port(q, d)?;
        let net = ew_derive::node_net(q, EndpointKey::Cp(f, idx))?;
        let gives = places.iter().any(|(_, n)| *n == net);
        gives.then(|| (net, device_tag_text(q, d)))
    });
    match own {
        Some((net, tag)) => {
            let others: Vec<_> = places.into_iter().filter(|(t, _)| *t != tag).collect();
            if others.is_empty() {
                return;
            }
            // Supplies joined in one net have one medium: there is none of its own to give.
            if others.iter().any(|(_, n)| *n != net) {
                row.link = Some(super::RowLink {
                    label: text!("row-link-medium-own"),
                    actions: vec![(
                        "fluid.medium_own",
                        serde_json::json!({ "device": device.map(|d| d.to_string()) }),
                    )],
                });
            }
            row.note = Some(text!(
                "note-medium-also-at",
                and_tags(others.into_iter().map(|(t, _)| t))
            ));
        }
        None if places.len() > 1 => {
            row.note = Some(text!(
                "note-medium-at-each",
                and_tags(places.into_iter().map(|(t, _)| t))
            ));
        }
        None => {}
    }
}

/// The connection points at which the net of each of `points` has its medium defined, each once: what taking the medium
/// off there removes.
pub(crate) fn medium_points(
    q: &Q,
    points: impl IntoIterator<Item = (Id<Function>, u16)>,
) -> Vec<ew_derive::CpRef> {
    let nets: BTreeSet<_> = (points.into_iter())
        .filter_map(|(f, idx)| ew_derive::node_net(q, EndpointKey::Cp(f, idx)))
        .collect();
    let mut out: Vec<ew_derive::CpRef> = Vec::new();
    for (_, d) in q.table::<ew_schema::MediumDef>().iter() {
        let at = EndpointKey::of(&d.at);
        let here = at
            .and_then(|k| ew_derive::node_net(q, k))
            .is_some_and(|n| nets.contains(&n));
        if let Some(cp) = at.and_then(ew_derive::CpRef::of).filter(|_| here)
            && !out.contains(&cp)
        {
            out.push(cp);
        }
    }
    out
}

/// A **Medium** row's value over its targets: what each carries in words ([`ew_derive::Effective::words`]), its value
/// the project medium where they carry one as it is defined, which its list then marks.
fn medium_row(q: &Q, cx: &SheetCx<'_>, kind: &'static str, per: Vec<(Carried, Provenance)>) -> Built {
    let options = q
        .table::<ew_schema::Medium>()
        .iter()
        .map(|(id, _)| id.as_uuid().to_string())
        .collect();
    let words: Vec<Option<crate::Text>> = per.iter().map(|(c, _)| c.medium.words(q)).collect();
    let one = (per.windows(2).all(|w| w[0].0.medium == w[1].0.medium))
        .then(|| per.first().and_then(|(c, _)| c.medium.defined()))
        .flatten();
    let per = (words.iter().zip(per))
        .map(|(w, (_, provenance))| (w.as_ref().map(|w| Value::String(w.english())), provenance))
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let value = match (value, one) {
        (RowValue::One { text, .. }, Some(m)) => RowValue::One {
            json: Value::String(m.as_uuid().to_string()),
            text,
        },
        (value, _) => value,
    };
    let mut b = derived(DerivedRow {
        kind,
        name: "medium",
        label: text!("field-word-medium").into(),
        partner: Some((
            "derived.medium",
            EditRoute::Command {
                command: DefineMedium::NAME.to_owned(),
            },
            false,
        )),
        category: Category::Part,
        ty: FieldType::Enum { options },
        value,
        provenance,
        actions: vec![RowAction::Edit],
    });
    // The words themselves, which the window writes in its language ("exhaust", "mixed").
    let mut phrases: Vec<crate::Text> = Vec::new();
    for w in words.into_iter().flatten() {
        if !phrases.contains(&w) {
            phrases.push(w);
        }
    }
    b.row.words = phrases;
    b
}

/// A source device's **Medium** row ([`source_port`]): the medium its port's net carries and where it is defined, set
/// as a tube's (`fluid.medium.define` at the port through [`Session::layout_edit`]); `None` for any other device.
/// Without a medium its chip says to choose one.
pub(super) fn source_medium_row(q: &Q, cx: &SheetCx<'_>, device: Id<Device>) -> Option<Built> {
    let (f, idx) = source_port(q, device)?;
    let carried = Carried::at(q, Some(EndpointKey::Cp(f, idx)), text!("via-no-medium-yet"));
    // A medium given to this source at its own port is its own (the row said "derived" for the
    // medium just chosen); one that reaches it from elsewhere is derived.
    let own = carried.def.is_some_and(|at| at.function == f && at.idx == idx);
    let provenance = if own {
        Provenance::Authored
    } else {
        Provenance::Derived {
            via: carried.via.clone(),
        }
    };
    Some(medium_row(q, cx, "device", vec![(carried, provenance)]))
}

/// The media of a fluid device, for its menu.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeviceMedia {
    /// Whether it is a source: its Medium row and menu set the medium.
    pub source: bool,
    /// The project medium a port of it carries as it is defined, the first in port order.
    pub defined: Option<Uuid>,
    /// Each distinct medium its fluid ports carry in words, in port order (`Compressed air, 6 bar`, `exhaust`); `None`
    /// for a port that carries none.
    pub carried: Vec<Option<crate::Text>>,
}

impl Session {
    /// The media of the fluid device `device` ([`DeviceMedia`]); `None` for a device without a fluid port.
    pub fn device_media(&self, device: Uuid) -> Option<DeviceMedia> {
        let q = self.query();
        let id = Id::from_uuid(device);
        let mut ports: Vec<(String, EndpointKey)> = q
            .idx()
            .functions_of_device(id)
            .flat_map(|f| {
                q.get::<ew_derive::FunctionCps>(f)
                    .iter()
                    .filter(|c| ew_derive::is_fluid(&c.discipline))
                    .map(|c| (c.designation.clone(), EndpointKey::Cp(f, c.idx)))
                    .collect::<Vec<_>>()
            })
            .collect();
        if ports.is_empty() {
            return None;
        }
        ports.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
        let mut carried = Vec::new();
        let mut defined = None;
        for (_, at) in ports {
            let medium = ew_derive::effective_at(&q, at);
            defined = defined.or(medium.defined().map(|m| m.as_uuid()));
            let one = medium.words(&q);
            if !carried.contains(&one) {
                carried.push(one);
            }
        }
        Some(DeviceMedia {
            source: source_port(&q, id).is_some(),
            defined,
            carried,
        })
    }

    /// Whether the medium of the fluid line or the source device `record` is defined in its own net, so that it can be
    /// taken off there.
    pub fn medium_defined_at(&self, record: Uuid) -> bool {
        let q = self.query();
        let port = self
            .line_end_cp(record)
            .map(|(f, idx)| (Id::from_uuid(f), idx))
            .or_else(|| source_port(&q, Id::from_uuid(record)));
        !medium_points(&q, port).is_empty()
    }

    /// The fluid sources of the project that are drawn (the air supplies, where a medium is chosen): each its tag
    /// and where its first drawing stands (`201-B4`), in natural order of the tag.
    pub fn fluid_sources(&self) -> Vec<(String, String)> {
        let q = self.query();
        let mut out: Vec<(String, String)> = q
            .devices()
            .iter()
            .map(|(id, _)| id)
            .filter(|d| source_port(&q, *d).is_some())
            .filter_map(|d| {
                let rep = q
                    .idx()
                    .functions_of_device(d)
                    .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                    .min()?;
                Some((device_tag_text(&q, d), rep_location(&q, rep)?))
            })
            .collect();
        out.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
        out
    }

    /// The supplies that give medium `medium` in the project, by their tags in natural order.
    pub fn medium_supplies(&self, medium: Uuid) -> Vec<String> {
        let mut tags: Vec<String> = (medium_places(&self.query(), Id::from_uuid(medium)).into_iter())
            .map(|(tag, _)| tag)
            .collect();
        tags.dedup();
        tags
    }

    /// The command that gives the supply `device` a medium of its own (`fluid.medium.edit {set, at}`): with the values
    /// of the medium it gives now, its name with the next free number ("Compressed air 2"), and the pressure `p_nom`
    /// where one is given; `None` for a device that is no supply or gives no medium.
    pub fn own_medium(&self, device: Uuid, p_nom: Option<ew_units::Dec3>) -> Option<EditMedium> {
        let q = self.query();
        let (function, idx) = source_port(&q, Id::from_uuid(device))?;
        let ew_derive::Effective::One(key) = ew_derive::effective_at(&q, EndpointKey::Cp(function, idx))
        else {
            return None;
        };
        let m = q.table::<ew_schema::Medium>().get(key.root())?.clone();
        let set = MediumParam {
            name: next_medium_name(&q, &m.name),
            code: m.code.clone(),
            discipline: m.discipline.clone(),
            p_nom: p_nom.unwrap_or(m.p_nom),
            quality: m.quality.clone(),
            t_range: m.t_range.clone(),
            colour: m.colour.clone(),
            default_tube: m.default_tube.clone(),
            line_kind_tubes: m.line_kind_tubes.clone(),
        };
        Some(EditMedium {
            medium: None,
            set: Some(set),
            at: vec![HintCp { function, idx }],
        })
    }

    /// The nominal pressure (bar) of the medium the supply `device` gives; `None` as for [`Session::own_medium`].
    pub fn supply_pressure(&self, device: Uuid) -> Option<ew_units::Dec3> {
        Some(self.own_medium(device, None)?.set?.p_nom)
    }

    /// The medium `medium` in words ([`ew_derive::medium_words`]); `None` for an ID that names none.
    pub fn medium_text(&self, medium: Uuid) -> Option<crate::Text> {
        let q = self.query();
        let media = q.table::<ew_schema::Medium>();
        media
            .get(Id::from_uuid(medium))
            .map(|m| ew_derive::medium_words(&q, m))
    }
}

/// The fluid ports of a device that is no source, one read-only row each (`port[n]`, in port order): what closes the
/// port, if anything (doc 11 §8.4 rule 10), then the medium the port carries in words and where it is defined, linked
/// to the Medium row of the source whose definition gives that medium; the value names the port's designation, the
/// medium (`null` for none, which the window writes as what to do) and, of a closed port, the function and the index
/// with whether a plug closes it.
pub(super) fn fluid_port_rows(q: &Q, device: Id<Device>) -> Vec<Built> {
    if source_port(q, device).is_some() {
        return Vec::new();
    }
    let (defs, functions) = (q.table::<ew_schema::MediumDef>(), q.functions());
    let mut ports: Vec<(Id<Function>, u16, String)> = q
        .idx()
        .functions_of_device(device)
        .flat_map(|f| {
            q.get::<ew_derive::FunctionCps>(f)
                .iter()
                .filter(|c| ew_derive::is_fluid(&c.discipline))
                .map(|c| (f, c.idx, c.designation.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    ports.sort_by(|a, b| ew_mltext::natural_cmp(&a.2, &b.2).then_with(|| (a.0, a.1).cmp(&(b.0, b.1))));
    let closed: Vec<ew_derive::ClosedPort> = (q.idx().functions_of_device(device))
        .flat_map(|f| ew_derive::closed_ports(q, f))
        .collect();
    ports
        .into_iter()
        .enumerate()
        .map(|(n, (f, idx, designation))| {
            let carried = Carried::at(q, Some(EndpointKey::Cp(f, idx)), text!("via-port-no-medium"));
            let closed = closed.iter().find(|c| (c.function, c.idx) == (f, idx));
            let medium_words = carried.medium.words(q);
            let words: Vec<crate::Text> = match closed {
                Some(c) => std::iter::once(closed_words(q, c))
                    .chain(medium_words.clone().map(|m| text!("props-port-behind", m)))
                    .collect(),
                None => medium_words.clone().into_iter().collect(),
            };
            // The project medium what it carries comes from.
            let medium = match &carried.medium {
                ew_derive::Effective::One(k) => Some(k.root()),
                _ => None,
            };
            // The source: the device whose port defines the medium (the first definition of it).
            let source = medium
                .and_then(|m| {
                    defs.iter()
                        .map(|(_, d)| d)
                        .filter(|d| d.medium == m)
                        .min_by_key(|d| d.id)
                })
                .and_then(|d| EndpointKey::of(&d.at).and_then(ew_derive::CpRef::of))
                .and_then(|cp| functions.get(cp.function)?.device);
            let mut json = serde_json::json!({
                "designation": designation,
                "medium": medium_words.as_ref().map(crate::Text::english),
            });
            if let Some(c) = closed {
                json["closed"] = serde_json::json!({
                    "function": f,
                    "idx": idx,
                    "plug": c.kind != ew_schema::ClosureKind::Silencer,
                });
            }
            let value = RowValue::One {
                json,
                text: (words.iter().map(crate::Text::english).collect::<Vec<_>>())
                    .join(super::PropRow::BETWEEN_WORDS),
            };
            let mut b = derived(DerivedRow {
                kind: "device",
                name: &format!("port[{n}]"),
                label: text!("props-port", designation.clone()).into(),
                partner: None,
                category: Category::Part,
                ty: FieldType::Text,
                value,
                provenance: Provenance::Derived { via: carried.via },
                actions: Vec::new(),
            });
            b.row.words = words;
            b.row.source = source.map(|d| SourceLink::Record {
                id: d.as_uuid(),
                row: "device/derived.medium".to_owned(),
            });
            b
        })
        .collect()
}

/// What closes the port `c`: "closed with plug EW-GEN-STP-2", "closed with a plug, no part", or the same of a silencer.
fn closed_words(q: &Q, c: &ew_derive::ClosedPort) -> crate::Text {
    let number = (c.part.as_ref())
        .and_then(|p| ew_derive::printed_part(q, p))
        .map(|p| p.item.part_number.as_str().to_owned());
    match (&c.kind, number) {
        (ew_schema::ClosureKind::Silencer, Some(number)) => text!("props-port-silencer", number),
        (ew_schema::ClosureKind::Silencer, None) => text!("props-port-silencer-no-part"),
        (_, Some(number)) => text!("props-port-plug", number),
        (_, None) => text!("props-port-plug-no-part"),
    }
}

/// An actuator's derived rows of its Duty group (doc 11 §5.7 "The window"), after its typed Cycles per minute, Load and
/// Speed: **Pressure** ("6 bar · Compressed air"), **Force advancing**, **Force retracting**, **Load share** (its chip
/// "above 70 %" above the project's share), **Air per cycle** ("1.482 Nl · tubes 0.447"), **Air per minute** and, with
/// a speed, **Flow needed** ("167 Nl/min · valve 400 l/min"), each `air_rows()`'s. An actuator not sized, without a
/// part or that no medium reaches has one row, `derived.air.why`, that says so, with Edit part… or Choose part….
pub(super) fn duty_rows(q: &Q, device: Id<Device>) -> Vec<Built> {
    use ew_derive::NotCounted;
    let air = q.get::<ew_derive::AirRows>(());
    let Some(a) = air.actuators.get(&device) else {
        return Vec::new();
    };
    let via = || Provenance::Derived {
        via: text!("via-air-rows"),
    };
    let row = |name: &str, label: crate::Text, words: Vec<crate::Text>, provenance: Provenance| {
        let mut b = derived(DerivedRow {
            kind: "device",
            name,
            label: label.into(),
            partner: None,
            category: Category::Structure,
            ty: FieldType::Text,
            value: RowValue::One {
                json: Value::Null,
                text: words
                    .iter()
                    .map(crate::Text::english)
                    .collect::<Vec<_>>()
                    .join(super::PropRow::BETWEEN_WORDS),
            },
            provenance,
            actions: Vec::new(),
        });
        b.row.words = words;
        b
    };
    let tag = ew_derive::short_tag(q, device);
    let why = match &a.not_counted {
        Some(NotCounted::NoMedium) => Some((text!("air-why-no-medium", tag), None)),
        Some(NotCounted::NoPressure) => Some((text!("air-why-no-pressure", tag), None)),
        Some(NotCounted::NoPart) => Some((
            text!("air-why-no-part", tag),
            Some(super::RowLink {
                label: text!("air-link-choose-part"),
                actions: vec![("part.choose", serde_json::json!({}))],
            }),
        )),
        Some(NotCounted::NotSized(fields)) => Some((
            text!(
                "air-why-not-sized",
                ew_derive::part_number(q, device),
                ew_derive::part_fields::fields_arg(fields)
            ),
            a.part.map(|p| super::RowLink {
                label: text!("air-link-edit-part"),
                actions: vec![(
                    "parts.open",
                    serde_json::json!({
                        "part": format!("id:{}", p.as_uuid()),
                        "field": fields.first().copied().unwrap_or_default(),
                    }),
                )],
            }),
        )),
        _ => None,
    };
    if let Some((words, link)) = why {
        let mut b = row(
            "air.why",
            text!("field-device-derived-air-why"),
            vec![words],
            via(),
        );
        b.row.link = link;
        return vec![b];
    }
    let plain = |d: ew_units::Dec3| crate::TextArg::Measured(d.to_string());
    // Litres of free air rounded to `n` places, printed with all of them as the lists print them (rule 15).
    let litres = |nl: i64, n: u8| {
        crate::TextArg::Measured(ew_reports::render::fixed(
            ew_derive::litres(nl, u32::from(n)),
            n,
            false,
        ))
    };
    let mut out = Vec::new();
    if let Some((low, high)) = a.pressure() {
        let name =
            a.a.or(a.b)
                .and_then(|p| {
                    q.table::<ew_schema::Medium>()
                        .get(p.medium)
                        .map(|m| m.name.clone())
                })
                .unwrap_or_default();
        let words = if low == high {
            text!("air-row-pressure", plain(high), crate::TextArg::Ml(name))
        } else {
            text!(
                "air-row-pressure-range",
                plain(low),
                plain(high),
                crate::TextArg::Ml(name)
            )
        };
        out.push(row(
            "air.pressure",
            text!("field-device-derived-air-pressure"),
            vec![words],
            via(),
        ));
    }
    let force = |f: Option<i64>| {
        f.map_or_else(
            || text!("air-row-none"),
            |f| text!("air-row-force", plain(ew_derive::newtons(f))),
        )
    };
    out.push(row(
        "air.force_adv",
        text!("field-device-derived-air-force-adv"),
        vec![force(a.force_adv)],
        via(),
    ));
    out.push(row(
        "air.force_retr",
        text!("field-device-derived-air-force-retr"),
        vec![force(a.force_retr)],
        via(),
    ));
    if let Some(share) = a.load_share() {
        let provenance = if a.above(air.load_warning) {
            Provenance::Derived {
                via: text!("via-air-above", plain(air.load_warning)),
            }
        } else {
            via()
        };
        let mut built = row(
            "air.load_share",
            text!("field-device-derived-air-load-share"),
            vec![text!("air-row-share", plain(share))],
            provenance,
        );
        // The grid has no warning tone for a row: the line under it says the share is passed (EW-FL-018 says it in
        // the header's findings).
        if a.above(air.load_warning) {
            built.row.note = Some(text!("via-air-above", plain(air.load_warning)));
        }
        out.push(built);
    }
    // After "≈" where a tube's length is an estimate.
    if let (Some(cycle), Some(tubes)) = (a.per_cycle, a.tubes) {
        let (cycle, tubes) = (litres(cycle, 3), litres(tubes, 3));
        let words = if a.approx {
            text!("air-row-cycle-approx", cycle, tubes)
        } else {
            text!("air-row-cycle", cycle, tubes)
        };
        out.push(row(
            "air.cycle",
            text!("field-device-derived-air-cycle"),
            vec![words],
            via(),
        ));
    }
    let minute = a.per_minute.map_or_else(
        || text!("air-row-none"),
        |n| {
            let n = litres(n, 1);
            if a.approx {
                text!("air-row-minute-approx", n)
            } else {
                text!("air-row-minute", n)
            }
        },
    );
    out.push(row(
        "air.minute",
        text!("field-device-derived-air-minute"),
        vec![minute],
        via(),
    ));
    if let Some(need) = a.flow_needed {
        let need = plain(ew_derive::litres(need, 0));
        let words = match a.valves.iter().filter_map(|v| v.qn).min() {
            Some(qn) => text!("air-row-flow", need, plain(qn)),
            None => text!("air-row-flow-no-valve", need),
        };
        out.push(row(
            "air.flow",
            text!("field-device-derived-air-flow"),
            vec![words],
            via(),
        ));
    }
    out
}

/// A cylinder's rows of its sensors (doc 11 §3.4, "Properties"): on an actuator **Driven by** (the valves whose tracked
/// target it is, with their outputs, "-201K1-Q1 · 14 Q0.0 / 12 Q0.1"; "—" without) and a row per position held with
/// Retracted and Extended always (`sensor[k]`, the topic Sensors): "-201B1 · I0.3 (105-C4)", a link to the sensor, or
/// "— add…" whose link Add sensors… ticks that position; on a mounted sensor **Mounted on** ("-201M1 · retracted", a link
/// to the actuator), while it is not connected **Electrical symbol** ([`sensor_draw_row`]) and **Input** (its input in
/// words, with Plug into an input… while it is not connected, else Go to where the input or its wiring is drawn).
pub(super) fn sensor_rows(q: &Q, device: Id<Device>) -> Vec<Built> {
    use ew_schema::SensorPosition;
    let mut out = Vec::new();
    let sep = super::PropRow::BETWEEN_WORDS;
    let plain = |s: String| crate::Text::bare(crate::TextArg::Plain(s));
    if ew_derive::is_actuator(q, device) {
        let rows = q.get::<ew_derive::ActuatorRows>(());
        let row = rows.iter().find(|r| r.device == device);
        let driven = row
            .filter(|r| !r.valves.is_empty())
            .map(|r| {
                let valves: Vec<String> = r.valves.iter().map(|v| ew_derive::short_tag(q, *v)).collect();
                match r.outputs.as_str() {
                    "" => valves.join(", "),
                    outputs => format!("{}{sep}{outputs}", valves.join(", ")),
                }
            })
            .unwrap_or_else(|| "—".to_owned());
        let valves: Vec<Value> = row
            .map(|r| {
                r.valves
                    .iter()
                    .map(|v| Value::String(v.as_uuid().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        out.push(derived(DerivedRow {
            kind: "device",
            name: "driven_by",
            label: text!("field-device-derived-driven-by").into(),
            partner: None,
            category: Category::Structure,
            ty: FieldType::Text,
            value: RowValue::One {
                json: Value::Array(valves),
                text: driven,
            },
            provenance: Provenance::Derived {
                via: text!("via-driven-by"),
            },
            actions: Vec::new(),
        }));
        let mounts = ew_derive::sensors_of(q, device);
        let mut at: Vec<SensorPosition> = mounts.iter().filter_map(|m| m.at.clone()).collect();
        for p in [SensorPosition::Retracted, SensorPosition::Extended] {
            if !at.contains(&p) {
                at.push(p);
            }
        }
        at.sort_by_key(|p| ew_derive::position_rank(Some(p)));
        for (k, p) in at.iter().enumerate() {
            let held = mounts.iter().find(|m| m.at.as_ref() == Some(p));
            let label: super::RowLabel = ew_derive::text::sensor_position_label(p).into();
            let position = serde_json::to_value(p).unwrap_or(Value::Null);
            let (ty, json, words, link) = match held {
                Some(m) => {
                    let input = ew_derive::sensor_input(q, m.sensor);
                    let words = vec![
                        plain(ew_derive::short_tag(q, m.sensor)),
                        crate::Text::bare(crate::TextArg::Ml(ew_derive::input_words(
                            q,
                            m.sensor,
                            input.as_ref(),
                        ))),
                    ];
                    let ty = FieldType::Link {
                        kind: "device".into(),
                    };
                    (ty, Value::String(m.sensor.as_uuid().to_string()), words, None)
                }
                None => {
                    let link = super::RowLink {
                        label: text!("sensor-link-add"),
                        actions: vec![(
                            "fluid.add_sensors",
                            serde_json::json!({
                                "actuators": [device.as_uuid().to_string()], "at": [position.clone()] }),
                        )],
                    };
                    (
                        FieldType::Text,
                        Value::Null,
                        vec![text!("sensor-row-add")],
                        Some(link),
                    )
                }
            };
            let text = words
                .iter()
                .map(crate::Text::english)
                .collect::<Vec<_>>()
                .join(sep);
            let mut b = derived(DerivedRow {
                kind: "device",
                name: &format!("sensor[{k}]"),
                label,
                partner: None,
                category: Category::Structure,
                ty,
                value: RowValue::One { json, text },
                provenance: Provenance::Derived {
                    via: text!("via-sensor-mount"),
                },
                actions: Vec::new(),
            });
            b.row.words = words;
            b.row.link = link;
            out.push(b);
        }
    }
    if let Some(m) = ew_derive::mount_of(q, device) {
        let position = m.at.as_ref().map_or_else(
            || text!("sensor-position-unknown"),
            ew_derive::text::sensor_position,
        );
        let words = vec![plain(ew_derive::short_tag(q, m.actuator)), position];
        let mut b = derived(DerivedRow {
            kind: "device",
            name: "mounted_on",
            label: text!("field-device-derived-mounted-on").into(),
            partner: None,
            category: Category::Structure,
            ty: FieldType::Link {
                kind: "device".into(),
            },
            value: RowValue::One {
                json: Value::String(m.actuator.as_uuid().to_string()),
                text: words
                    .iter()
                    .map(crate::Text::english)
                    .collect::<Vec<_>>()
                    .join(sep),
            },
            provenance: Provenance::Derived {
                via: text!("via-sensor-mount"),
            },
            actions: Vec::new(),
        });
        b.row.words = words;
        out.push(b);
        let input = ew_derive::sensor_input(q, device);
        // A sensor that reaches no input offers its two ways in the order its menus do, each as a row's own link: Draw
        // on an electrical page… (or Go to where it is drawn), then Plug into an input… (Plug in instead… where it is
        // drawn) on the Input row below.
        if input.is_none() {
            out.push(sensor_draw_row(q, device));
        }
        let listed = crate::TextArg::Ml(ew_derive::input_words(q, device, input.as_ref()));
        // The list's words say a plugged input's way; the row says a wired one's too ("I0.3 (105-C4), wired").
        let words = vec![match &input {
            Some(i) if i.way == ew_derive::SensorWay::Wired => text!("sensor-input-row-wired", listed),
            _ => crate::Text::bare(listed),
        }];
        let id = device.as_uuid().to_string();
        // Where its input is drawn: a plugged input's cell or box, a wired sensor's electrical symbol.
        let place = match &input {
            Some(i) if i.way == ew_derive::SensorWay::Plugged => {
                ew_derive::input_rep(q, i.channel).and_then(|r| ew_derive::rep_place_text(q, r))
            }
            Some(_) => ew_derive::electrical_place(q, device),
            None => None,
        };
        let link = match (&input, place) {
            (None, _) => Some(super::RowLink {
                label: match ew_derive::electrical_place(q, device) {
                    Some(_) => text!("sensor-link-plug-instead"),
                    None => text!("sensor-link-plug"),
                },
                actions: vec![(
                    "fluid.plug_sensor",
                    serde_json::json!({ "sensors": [id.clone()] }),
                )],
            }),
            (Some(_), Some(place)) => Some(super::RowLink {
                label: text!("sensor-link-go", place.clone()),
                actions: vec![("nav.goto", serde_json::json!({ "text": place }))],
            }),
            (Some(_), None) => None,
        };
        let mut b = derived(DerivedRow {
            kind: "device",
            name: "sensor_input",
            label: text!("field-device-derived-sensor-input").into(),
            partner: None,
            category: Category::Structure,
            ty: FieldType::Text,
            value: RowValue::One {
                json: serde_json::json!({ "sensor": id }),
                text: words
                    .iter()
                    .map(crate::Text::english)
                    .collect::<Vec<_>>()
                    .join(sep),
            },
            provenance: Provenance::Derived {
                via: text!("via-sensor-input"),
            },
            actions: Vec::new(),
        });
        b.row.words = words;
        b.row.link = link;
        out.push(b);
    }
    out
}

/// A mounted sensor's **Electrical symbol** row while it reaches no input: "not drawn" with the link Draw on an
/// electrical page…, where it is drawn a link to the place, or the words that its part has no electrical symbol; the
/// entry its menus offer first, so that the Properties show both ways, this one above the Input row's Plug into an
/// input….
fn sensor_draw_row(q: &Q, device: Id<Device>) -> Built {
    let id = device.as_uuid().to_string();
    let (words, link) = match (
        ew_derive::electrical_function(q, device),
        ew_derive::electrical_place(q, device),
    ) {
        (None, _) => (text!("sensor-draw-none"), None),
        (Some(_), None) => (
            text!("sensor-draw-not-drawn"),
            Some(super::RowLink {
                label: text!("sensor-link-draw"),
                actions: vec![(
                    "fluid.draw_sensor",
                    serde_json::json!({ "sensors": [id.clone()] }),
                )],
            }),
        ),
        (Some(_), Some(place)) => (
            crate::Text::bare(crate::TextArg::Plain(place.clone())),
            Some(super::RowLink {
                label: text!("sensor-link-go", place.clone()),
                actions: vec![("nav.goto", serde_json::json!({ "text": place }))],
            }),
        ),
    };
    let mut b = derived(DerivedRow {
        kind: "device",
        name: "sensor_draw",
        label: text!("field-device-derived-sensor-draw").into(),
        partner: None,
        category: Category::Structure,
        ty: FieldType::Text,
        value: RowValue::One {
            json: serde_json::json!({ "sensor": id }),
            text: words.english(),
        },
        provenance: Provenance::Derived {
            via: text!("via-sensor-mount"),
        },
        actions: Vec::new(),
    });
    b.row.words = vec![words];
    b.row.link = link;
    b
}
