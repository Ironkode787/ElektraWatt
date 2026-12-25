// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-POT rules (doc 15 §4.3; content in doc 08 §3, §8.1, §8.2).
//!
//! # Determinism
//!
//! Every order, text, target and fingerprint here follows the project's content and printed keys, never the IDs of
//! a new project: definitions rank in natural order of their names, the discriminator member
//! of a potential without a definition is its first member CP by printed text, and a note of a bond
//! closure is reported by the potential of its subject that prints first. An ID decides only between two
//! things that print alike.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use ew_derive::{
    AttrConflict, BondCarrierQ, ChannelStates, ChannelsByCp, ConnWireProps, CpRef, DefAttr, DeriveNote,
    DeviceTag, DrawnPageOrder, EffectiveState, EndKind, FlowBfs, FunctionCps, FunctionLinksOf, NoteFact,
    PageRef, PhysicalWire, PhysicalWiresOf, PotentialAttrsOf, PotentialFlow, PotentialId, PotentialNameOf,
    PotentialPartition, Q, RailLocation, RailTerminalOf, UnfedDevices, WireNumbers, bonds_of_potential,
    colour_text, cp_label, cp_point, cp_text, csa_short_of, csa_with_unit, device_location, joined_points,
    potential_id_at, potential_part, ranked_defs, required_rating, wire_props_below_overrides,
};
use ew_ids::Id;
use ew_mltext::natural_cmp;
use ew_model::EndpointKey;
use ew_schema::{
    BondKind, Channel, ColourCode, Connection, ContactKind, Csa, Device, Discipline, Function, FunctionKind,
    IecColour, Kind, Page, PotentialEarthing, PotentialType, StructureNode,
};
use ew_units::Dec3;

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::term::{full_tag, location_text};
use crate::rules::{Named, listed, sentences, wire_ends};
use ew_l10n::{Text, TextArg};

mod earth;

pub use earth::*;

/// A CP as a finding's sentence names it: a designation the function shares between pins carries
/// its position in words, "-1A4 pin − (2nd)", never the label's `#2`; any other CP is named by its label. The parts
/// go to the Fluent patterns as `cp_shared`, `cp_tag`, `cp_pin` and `cp_nth` (an ordinal number), so that each
/// language words the position itself; `cp` stays the label.
pub(crate) struct PinWords {
    /// The tag, the designation and the position, when the designation is shared.
    shared: Option<(String, String, u32)>,
}

impl PinWords {
    pub(crate) fn of(q: &Q, cp: CpRef) -> PinWords {
        match cp.label_parts(q) {
            Some((tag, pin, Some(n))) => PinWords {
                shared: Some((tag, pin, n)),
            },
            _ => PinWords { shared: None },
        }
    }

    /// `finding` with the pin's Fluent arguments.
    pub(crate) fn args(&self, finding: Finding) -> Finding {
        match &self.shared {
            Some((tag, pin, n)) => finding
                .arg("cp_shared", "yes")
                .arg("cp_tag", tag.clone())
                .arg("cp_pin", pin.clone())
                .arg("cp_nth", TextArg::Number(i64::from(*n))),
            None => finding.arg("cp_shared", "no"),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The targets of a potential

/// The targets of a potential's findings, the key their fingerprints are computed from, and the suffix of their
/// discriminators.
#[derive(Clone, Debug, Default)]
pub(crate) struct PotTargets {
    /// The display targets: every definition, or, without one, the function of every member CP (interruption
    /// points included), so a finding shows on whichever of them is selected.
    pub targets: Vec<Target>,
    /// The identity the fingerprint is computed from: the potential's identity definition (its smallest
    /// definition ID, the potential's ID, as before), or the function of its discriminator member. A waiver keeps
    /// matching when a member or a further definition is added or removed.
    pub key: Vec<Target>,
    /// `@<function>:<idx>` of the discriminator member of a potential without a definition, empty otherwise. It
    /// enters only the fingerprint and the report's discriminator, never a printed text or an order.
    pub suffix: String,
}

impl PotTargets {
    /// A finding of `meta` about the potential, with `extra` targets (a function, the bonds counted), which join both
    /// the display targets and the fingerprint key.
    fn finding(
        &self,
        meta: &'static RuleMeta,
        extra: &[Target],
        discriminator: String,
        subject: String,
    ) -> Finding {
        let key: Vec<Target> = self.key.iter().chain(extra).copied().collect();
        Finding::new(
            meta,
            self.targets.iter().chain(extra).copied(),
            discriminator,
            subject,
        )
        .keyed_on(&key)
    }
}

/// The targets of a potential (see [`PotTargets`]).
///
/// The discriminator member of a potential without a definition is its first member CP in printed order:
/// device CPs before interruption points, then `<tag>:<designation>` in natural order (the printed key),
/// then the CP index, the CP ID only between two CPs that print alike on two functions. Before, it was the
/// smallest CP ID, random in a new project. The potential is read as its own part of the partition.
pub(crate) fn potential_targets(q: &Q, p: PotentialId) -> PotTargets {
    let part = potential_part(q, p);
    let Some(potential) = part.get(p) else {
        return PotTargets::default();
    };
    match p {
        PotentialId::Def(d) => PotTargets {
            targets: potential
                .defs
                .iter()
                .map(|x| Target::new(Kind::PotentialDef, *x))
                .collect(),
            key: vec![Target::new(Kind::PotentialDef, d)],
            suffix: String::new(),
        },
        PotentialId::Cp(_) => {
            let is_ip = |f: Id<Function>| potential.ips.binary_search(&f).is_ok();
            let member = potential
                .cps
                .iter()
                .map(|c| ((is_ip(c.function), cp_text(q, *c)), *c))
                .min_by(|((ia, ta), a), ((ib, tb), b)| {
                    ia.cmp(ib)
                        .then_with(|| natural_cmp(ta, tb))
                        .then_with(|| ta.cmp(tb))
                        .then_with(|| a.idx.cmp(&b.idx))
                        .then_with(|| a.id().cmp(&b.id()))
                })
                .map(|(_, c)| c);
            let Some(member) = member else {
                return PotTargets::default();
            };
            PotTargets {
                targets: potential
                    .cps
                    .iter()
                    .map(|c| Target::new(Kind::Function, c.function))
                    .collect(),
                key: vec![Target::new(Kind::Function, member.function)],
                suffix: format!("@{}:{}", member.function, member.idx),
            }
        }
    }
}

/// The display name of a potential, as the derivation prints it.
pub(crate) fn potential_name(q: &Q, p: PotentialId) -> String {
    q.get::<PotentialNameOf>(p).name.text.clone()
}

/// The order of potentials by their printed names: natural order, then bytes, then the ID.
fn by_name(q: &Q, a: PotentialId, b: PotentialId) -> std::cmp::Ordering {
    let (na, nb) = (potential_name(q, a), potential_name(q, b));
    natural_cmp(&na, &nb)
        .then_with(|| na.cmp(&nb))
        .then_with(|| a.cmp(&b))
}

/// The potential, of `candidates`, that reports a finding they share: the first by printed name.
fn owner(q: &Q, candidates: impl IntoIterator<Item = PotentialId>) -> Option<PotentialId> {
    candidates.into_iter().min_by(|a, b| by_name(q, *a, *b))
}

/// Whether the potential `p` reports the findings about `wire`: a wire of one potential is its own; a bond wire,
/// which belongs to both potentials of its bond (and is extracted with every potential of the bond closure), is
/// reported by the one that prints first.
pub(crate) fn owns_wire(q: &Q, p: PotentialId, wire: &PhysicalWire) -> bool {
    owner(q, wire.potentials.iter().copied()) == Some(p)
}

/// The final type of a potential: its flow entry's (own or propagated), else its own.
pub(crate) fn final_type(q: &Q, p: PotentialId) -> Option<PotentialType> {
    q.get::<PotentialFlow>(p)
        .as_ref()
        .as_ref()
        .and_then(|e| e.ptype.as_ref().map(|a| a.value.clone()))
        .or_else(|| {
            q.get::<PotentialAttrsOf>(p)
                .ptype
                .as_ref()
                .map(|a| a.value.clone())
        })
}

/// A wire as a message prints it: its wire number (`101.3`), a core as `<cable>/<core>` (`-3W1/BU`), else its two
/// ends (`-X1:1/a–-K1:A1`).
pub(crate) fn wire_text(q: &Q, wire: &PhysicalWire) -> String {
    if let Some(n) = q.get::<WireNumbers>(()).number(wire.id) {
        return n.label.clone();
    }
    if let Some(c) = wire.core.and_then(|c| q.conductors().get(c)) {
        let cable = q
            .get::<DeviceTag>(c.cable)
            .as_ref()
            .as_ref()
            .map(|t| t.short())
            .unwrap_or_else(|| "?".to_owned());
        return format!("{cable}/{}", c.core.as_str());
    }
    format!(
        "{}–{}",
        cp_label(q, wire.ends[0].cp),
        cp_label(q, wire.ends[1].cp)
    )
}

/// The connection point record of a CP.
fn cp_of(q: &Q, cp: CpRef) -> Option<ew_derive::Cp> {
    q.get::<FunctionCps>(cp.function)
        .iter()
        .find(|c| c.idx == cp.idx)
        .cloned()
}

/// The findings of the `Connectivity` notes of `PhysicalWiresOf(p)` with `code`: targets are the potential's, the
/// discriminator is the note's subject (a connection or function ID).
///
/// `PhysicalWiresOf(p)` extracts the wires of the whole bond closure of `p` (doc 08 §3.8), so every potential of the
/// closure sees the same notes; each note is reported once, by the potential of its subject that prints first
/// ([`note_owner`]).
fn wire_note_findings(q: &Q, meta: &'static RuleMeta, p: PotentialId) -> Vec<Finding> {
    let wires = q.get::<PhysicalWiresOf>(p);
    let pt = potential_targets(q, p);
    let name = potential_name(q, p);
    wires
        .notes
        .iter()
        .filter_map(|note| match note {
            DeriveNote::Connectivity {
                code, fact, subject, ..
            } if *code == meta.id && note_owner(q, p, &wires.wires, *subject) == Some(p) => {
                // EW-POT-011's message in plain words, from its Fluent pattern: which junction or group of
                // interruption points, where, and the wires that meet there. The message leads with the potential,
                // so the Messages row, which shows a subject the message leads with once, names it once.
                if meta.id == JUNCTION_FEED_AMBIGUOUS.id {
                    let args = feed_place(q, &wires.wires, *subject);
                    let mut f = pt
                        .finding(meta, &[], subject.to_string(), name.clone())
                        .arg("potential", name.clone());
                    for (k, v) in args {
                        f = f.arg(k, v);
                    }
                    return Some(f);
                }
                // The other notes in each language's pattern, from the note's fact: the wire or connection the note is
                // about, and its form.
                let (form, about) = if meta.id == RING_IN_DRAWING_GRAPH.id {
                    ("ring", connection_text(q, subject.cast()))
                } else {
                    match fact {
                        NoteFact::Conductor => {
                            ("conductor", carrier_wire_text(q, &wires.wires, subject.cast()))
                        }
                        NoteFact::Override => {
                            ("override", carrier_wire_text(q, &wires.wires, subject.cast()))
                        }
                        _ => ("other", Named::from(String::new())),
                    }
                };
                let f = pt
                    .finding(meta, &[], subject.to_string(), name.clone())
                    .arg("form", form)
                    .arg("wire", about);
                Some(f)
            }
            _ => None,
        })
        .collect()
}

/// A connection by its ends as messages print a wire without a number (`-X1:1–-K1:A1`), a junction end as
/// `junction`; empty for a subject that names no connection.
fn connection_text(q: &Q, subject: Id<Connection>) -> Named {
    let Some(c) = q.connections().get(subject) else {
        return String::new().into();
    };
    let end = |e: &ew_schema::Endpoint| match EndpointKey::of(e) {
        Some(EndpointKey::Cp(f, i)) => TextArg::from(cp_label(q, CpRef::new(f, i))),
        _ => ew_derive::text::record_name(ew_schema::Kind::Junction).into(),
    };
    wire_ends(end(&c.a), end(&c.b)).into()
}

/// The wire whose carrier connection `subject` names, as [`wire_text`] prints it, else the connection by its ends.
fn carrier_wire_text(q: &Q, wires: &[PhysicalWire], subject: Id<Connection>) -> Named {
    wires
        .iter()
        .find(|w| w.constituents.contains(&subject))
        .map_or_else(|| connection_text(q, subject), |w| wire_text(q, w).into())
}

/// EW-POT-011's place as the arguments of the rule's pattern: the selector `place` (`junction`, `ip`, `other`), `cell`
/// (empty without a frame grid), `page`, `group` (the interruption points' name) and `wires` (the wires that meet
/// there, in natural order).
fn feed_place(q: &Q, wires: &[PhysicalWire], subject: Id<()>) -> Vec<(&'static str, TextArg)> {
    let uuid = Some(subject.as_uuid());
    let wire_of = |c: Id<Connection>| {
        wires
            .iter()
            .find(|w| w.constituents.contains(&c))
            .map_or_else(|| connection_text(q, c), |w| wire_text(q, w).into())
    };
    let wires_listed = |conns: Vec<Id<Connection>>| {
        let mut out: Vec<Named> = conns.into_iter().map(wire_of).collect();
        out.sort_by(|a, b| a.order(b));
        out.dedup_by(|a, b| a.english() == b.english());
        listed(out)
    };
    let folio = |p: Id<Page>| q.pages().get(p).map(|p| ew_derive::folio_label(p).to_string());
    if let Some(j) = uuid.and_then(|u| q.junctions().get(Id::from_uuid(u)))
        && let Some(page) = folio(j.page)
    {
        let cell = q
            .get::<ew_derive::CellOf>((j.page, j.at))
            .as_ref()
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let list = wires_listed(j.sequence.clone());
        return vec![
            ("place", "junction".into()),
            ("at", if cell.is_empty() { "folio" } else { "cell" }.into()),
            ("cell", cell.into()),
            ("page", page.into()),
            ("wires", list),
        ];
    }
    let f: Option<Id<Function>> = uuid.map(Id::from_uuid);
    if let Some((f, FunctionKind::Ip(ip))) = f.and_then(|f| q.functions().get(f).map(|x| (f, x.kind.clone())))
    {
        let conns: Vec<Id<Connection>> = q
            .idx()
            .connected_cps_of_function(f)
            .iter()
            .flat_map(|(_, c)| c.iter().copied())
            .collect();
        let list = wires_listed(conns);
        return vec![
            ("place", "ip".into()),
            ("group", ip.name.to_string().into()),
            ("wires", list),
        ];
    }
    vec![("place", "other".into())]
}

/// The potential that reports a wire note about `subject`: of the potentials the subject lies in (a wire's
/// or a connection's ends, a function's CPs, a junction), the one that prints first; `p` itself when the subject is
/// none of these.
fn note_owner(q: &Q, p: PotentialId, wires: &[PhysicalWire], subject: Id<()>) -> Option<PotentialId> {
    let mut pots: BTreeSet<PotentialId> = BTreeSet::new();
    for w in wires {
        if w.id.cast() == subject || w.constituents.iter().any(|c| c.cast() == subject) {
            pots.extend(w.potentials.iter().copied());
        }
    }
    if pots.is_empty() {
        let uuid = subject.as_uuid();
        let partition = q.get::<PotentialPartition>(());
        let at = |e: EndpointKey| partition.potential_at(e).map(|x| x.id);
        let conn: Id<Connection> = Id::from_uuid(uuid);
        if let Some(c) = q.connections().get(conn) {
            pots.extend(
                [&c.a, &c.b]
                    .into_iter()
                    .filter_map(EndpointKey::of)
                    .filter_map(at),
            );
        }
        let f: Id<Function> = Id::from_uuid(uuid);
        if q.functions().contains(f) {
            pots.extend(
                q.get::<FunctionCps>(f)
                    .iter()
                    .filter_map(|c| at(EndpointKey::Cp(f, c.idx))),
            );
        }
        pots.extend(at(EndpointKey::Junction(Id::from_uuid(uuid))));
    }
    if pots.is_empty() {
        return Some(p);
    }
    owner(q, pots)
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-001

/// EW-POT-001 "Type or voltage conflict" (doc 15 §4.3): conflict, o r, error, potential.
pub const TYPE_OR_VOLTAGE_CONFLICT: RuleMeta = RuleMeta {
    id: "EW-POT-001",
    message: key!("rule-ew-pot-001"),
    code: "005001",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-001: two definitions or member roles of one potential disagree on type, voltage, environment or
/// circuit class (doc 08 §3.6), or a pass-through function joins two potentials of different types or voltages.
///
/// - **Attributes:** one finding per potential with conflicts, discriminator `attrs` (plus the CP index
///   suffix of a potential without a definition). Each conflict is one sentence in the trade's words: what is wired
///   to what (connection points by tag and pin, definitions by name and point, each with what it is: "neutral N",
///   "plus L+", "24 V", "DC"), on which page, why that is a fault and what to do (the attributes `conflict-…` of
///   the rule's message). The definitions rank in natural order of their names: the first applies its values,
///   every definition is a target. Which pairs of roles are a fault is `role_compatible`'s (`ew-derive`).
/// - **Voltages:** what a definition or an output states against what applies, and the two sides of a pass-through, where
///   `voltages_meet` (`ew-derive`, doc 08 §14.13) says that they may not. The sentence names both with what they state.
/// - **0 V joined to PE** (the attribute `conflict-earth`): a 0 V that meets protective earth other than by a wire
///   drawn straight from a 0 V point to an earth point (that wire is the bond, doc 08 §3.7). When the member CPs
///   carry both a 0 V role and `PE`, the finding carries the quick fix "Declare 0 V–PE bond (PELV)", a `bond.create
///   {a, b, kind: pelv_0v_pe, via}` on the potential's carrier connection (`bond_carrier`), which keeps 0 V and PE
///   as two potentials; without a carrier (none, or a tie on the printed keys) it has no fix, and the sentence says
///   to declare the bond with Draw ▸ Connect ▸ Bond.
/// - **Flow:** one finding per pass-through conflict whose first side is the potential, discriminator
///   `flow` (plus the suffix), targets the potential's and the function.
#[derive(Clone, Copy, Debug)]
pub struct TypeOrVoltageConflict;

impl Rule for TypeOrVoltageConflict {
    fn meta(&self) -> &'static RuleMeta {
        &TYPE_OR_VOLTAGE_CONFLICT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let pt = potential_targets(q, p);
        let suffix = &pt.suffix;
        let attrs = q.get::<PotentialAttrsOf>(p);
        if !attrs.conflicts.is_empty() {
            let (shown, more) = shown_conflicts(&attrs.conflicts);
            let mut pieces: Vec<Text> = Vec::new();
            let mut said = false;
            for piece in shown.iter().map(|c| conflict_piece(q, c)) {
                // Every voltage is held against the one that applies: what to do is said once.
                let voltage = piece.attribute == "conflict-voltage";
                pieces.push(piece.text(voltage && said));
                said |= voltage;
            }
            let mut fix = None;
            if zero_volt_meets_pe(q, p)
                && let Some(c) = *q.get::<BondCarrierQ>(p)
            {
                fix = Some(QuickFix {
                    label: text!("fix-declare-pelv-bond"),
                    command: "bond.create".to_owned(),
                    params: serde_json::json!({
                        "a": endpoint_param(c.a),
                        "b": endpoint_param(c.b),
                        "kind": "pelv_0v_pe",
                        "via": c.via.to_string(),
                    }),
                });
            }
            // The text names at most [`SHOWN_MEMBER_CPS`] member CPs.
            let finding = pt
                .finding(
                    &TYPE_OR_VOLTAGE_CONFLICT,
                    &[],
                    format!("attrs{suffix}"),
                    potential_name(q, p),
                )
                .arg("form", "attrs")
                // The shown conflicts, one sentence each.
                .arg("conflicts", sentences(pieces))
                .arg(
                    "more",
                    if more > 0 {
                        more.to_string()
                    } else {
                        "none".to_owned()
                    },
                );
            out.push(match fix {
                Some(fix) => finding.with_fix(fix),
                None => finding,
            });
        }
        let flow = q.get::<FlowBfs>(());
        for c in flow.conflicts.iter().filter(|c| c.a == p) {
            // The device tag, never the function's ID: no finding text depends on IDs.
            let tag = q
                .functions()
                .get(c.function)
                .and_then(|f| f.device)
                .map_or_else(|| "?".into(), |d| full_tag(q, d, "?"));
            let own = |x: PotentialId| {
                let attrs = q.get::<PotentialAttrsOf>(x);
                match (&attrs.ptype, c.attr) {
                    (Some(t), DefAttr::Type) => type_words(&t.value),
                    _ => volts_words(attrs.stated.voltage, attrs.stated.ac_dc.as_ref()),
                }
            };
            out.push(
                pt.finding(
                    &TYPE_OR_VOLTAGE_CONFLICT,
                    &[Target::new(Kind::Function, c.function)],
                    format!("flow{suffix}"),
                    potential_name(q, p),
                )
                .arg("form", "flow")
                .arg("device", tag)
                .arg("from", own(c.a))
                .arg("to", own(c.b)),
            );
        }
        out
    }
}

/// The most member-CP conflicts an EW-POT-001 message names; the rest are counted ("3 more connection points …").
pub(crate) const SHOWN_MEMBER_CPS: usize = 3;

/// The conflicts an EW-POT-001 message shows, in the order found: every conflict but a member CP's role against the
/// defined type after the first [`SHOWN_MEMBER_CPS`] of them; and how many of those it leaves out.
fn shown_conflicts(conflicts: &[AttrConflict]) -> (Vec<&AttrConflict>, usize) {
    let mut members = 0;
    let mut shown = Vec::new();
    for c in conflicts {
        if matches!(c, AttrConflict::Role { .. }) {
            members += 1;
            if members > SHOWN_MEMBER_CPS {
                continue;
            }
        }
        shown.push(c);
    }
    (shown, members.saturating_sub(SHOWN_MEMBER_CPS))
}

/// A potential type as the lists print it ([`ew_derive::text::potential_type`]), in the reader's language.
pub(crate) fn type_words(t: &PotentialType) -> TextArg {
    ew_derive::text::potential_type(t).into()
}

/// One conflict of an EW-POT-001 message: the message that words it (`pot-conflict-…`) and its arguments, two sides
/// `a` and `b` (a connection point or a definition, each with what it is) and the page of `b`.
struct ConflictPiece {
    attribute: &'static str,
    a: String,
    a_kind: TextArg,
    b: String,
    b_kind: TextArg,
    page: Option<String>,
}

impl ConflictPiece {
    /// The conflict's sentence, without why and what to do where another voltage said it (`again`). A name's tabs and line
    /// breaks print as spaces.
    fn text(self, again: bool) -> Text {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let (a, b) = (clean(&self.a), clean(&self.b));
        let page: TextArg = match &self.page {
            Some(page) => text!("pot-conflict-on-page", clean(page)).into(),
            None => TextArg::Plain(String::new()),
        };
        let (ak, bk) = (self.a_kind, self.b_kind);
        match self.attribute {
            "conflict-voltage" if again => text!("pot-conflict-voltage-more", a, ak, b, bk),
            "conflict-voltage" => text!("pot-conflict-voltage", a, ak, b, bk, page),
            "conflict-environment" => text!("pot-conflict-environment", a, ak, b, bk, page),
            "conflict-class" => text!("pot-conflict-class", a, ak, b, bk, page),
            "conflict-role" => text!("pot-conflict-role", a, ak, b, bk, page),
            "conflict-roles" => text!("pot-conflict-roles", a, ak, b, bk, page),
            "conflict-earth" => text!("pot-conflict-earth", a, ak, b, bk, page),
            _ => text!("pot-conflict-type", a, ak, b, bk, page),
        }
    }
}

/// The folio the connection point `idx` of function `f` is drawn on, as its page prints it: the page of the drawing
/// that draws that point (`ew_derive::cp_rep`; a card over pages, the page of its share); `None` for a point drawn
/// nowhere.
fn cp_page(q: &Q, f: Id<Function>, idx: u16) -> Option<String> {
    let rep = ew_derive::cp_rep(q, f, idx)?;
    let page = q.reps().get(rep)?.page;
    q.pages().get(page).map(|p| ew_derive::folio_label(p).to_string())
}

/// The folio of a potential definition's point.
fn def_page(q: &Q, def: &ew_schema::PotentialDef) -> Option<String> {
    match def.at {
        ew_schema::Endpoint::Cp(f, idx) => cp_page(q, f, idx),
        ew_schema::Endpoint::Junction(j) => {
            let page = q.junctions().get(j)?.page;
            q.pages().get(page).map(|p| ew_derive::folio_label(p).to_string())
        }
        _ => None,
    }
}

/// A definition as a conflict names it: its name and the point it stands at (`24V at -G1:+`).
/// A definition at an interruption point or a junction (no device) is named by its name alone.
fn def_label(q: &Q, def: &ew_schema::PotentialDef) -> String {
    match def.at {
        ew_schema::Endpoint::Cp(f, idx) if q.functions().get(f).is_some_and(|x| x.device.is_some()) => {
            format!("{} at {}", def.name.as_str(), cp_text(q, CpRef::new(f, idx)))
        }
        _ => def.name.as_str().to_owned(),
    }
}

/// What a definition sets of `attr`, in words (`24 V`, `DC`, `control circuit`); empty when it sets none.
fn def_attr_words(def: &ew_schema::PotentialDef, attr: DefAttr) -> TextArg {
    use ew_schema::AcDc;
    let none = || TextArg::Plain(String::new());
    match attr {
        DefAttr::Type => def.ptype.as_ref().map_or_else(none, type_words),
        DefAttr::Voltage => volts_words(def.voltage, def.env.ac_dc.as_ref()),
        DefAttr::Environment => {
            let env = &def.env;
            let mut parts: Vec<TextArg> = Vec::new();
            match &env.ac_dc {
                Some(AcDc::Ac) => parts.push("AC".into()),
                Some(AcDc::Dc) => parts.push("DC".into()),
                Some(AcDc::Unknown(_)) => parts.push(text!("word-current-newer").into()),
                None => {}
            }
            if let Some(f) = env.frequency {
                parts.push(format!("{f} Hz").into());
            }
            match &env.earthing {
                Some(PotentialEarthing::Pelv) => parts.push("PELV".into()),
                Some(PotentialEarthing::Selv) => parts.push("SELV".into()),
                Some(PotentialEarthing::Floating) => parts.push(text!("word-earthing-floating").into()),
                Some(PotentialEarthing::Unknown(_)) => parts.push(text!("word-earthing-newer").into()),
                None => {}
            }
            listed(parts)
        }
        DefAttr::Class => def
            .circuit_class
            .as_ref()
            .map_or_else(none, |c| ew_derive::text::circuit_class(c).into()),
    }
}

/// A voltage with its AC or DC (`24 V DC`), or the current alone (`DC`); empty for neither.
fn volts_words(voltage: Option<ew_units::Dec3>, ac_dc: Option<&ew_schema::AcDc>) -> TextArg {
    use ew_schema::AcDc;
    let words = match (voltage, ac_dc) {
        (Some(v), current) => super::fluid_media::volts(v, current),
        (None, Some(AcDc::Ac)) => "AC".to_owned(),
        (None, Some(AcDc::Dc)) => "DC".to_owned(),
        (None, _) => String::new(),
    };
    TextArg::Plain(words)
}

/// Whether two types are a 0 V and a protective earth: the pair a drawn wire bonds (doc 08 §3.7).
fn zero_volt_and_pe(a: &PotentialType, b: &PotentialType) -> bool {
    let zero = |t: &PotentialType| matches!(t, PotentialType::M | PotentialType::LMinus);
    (zero(a) && *b == PotentialType::Pe) || (zero(b) && *a == PotentialType::Pe)
}

/// The piece of one conflict (see [`ConflictPiece`]). A 0 V that meets protective earth is the `earth` form, the 0 V
/// side first.
fn conflict_piece(q: &Q, c: &AttrConflict) -> ConflictPiece {
    let defs = q.potential_defs();
    match c {
        AttrConflict::Defs { attr, def, applied } => {
            let (d, a) = (defs.get(*def), defs.get(*applied));
            let attribute = match attr {
                DefAttr::Type => match (d.and_then(|x| x.ptype.as_ref()), a.and_then(|x| x.ptype.as_ref())) {
                    (Some(x), Some(y)) if zero_volt_and_pe(x, y) => "conflict-earth",
                    _ => "conflict-type",
                },
                DefAttr::Voltage => "conflict-voltage",
                DefAttr::Environment => "conflict-environment",
                DefAttr::Class => "conflict-class",
            };
            let side = |x: Option<&std::sync::Arc<ew_schema::PotentialDef>>| {
                x.map_or_else(
                    || (String::new(), TextArg::Plain(String::new())),
                    |x| (def_label(q, x), def_attr_words(x, *attr)),
                )
            };
            let ((mut a_text, mut a_kind), (mut b_text, mut b_kind)) = (side(d), side(a));
            let mut page = a.and_then(|x| def_page(q, x));
            // The 0 V side first.
            if attribute == "conflict-earth" && d.and_then(|x| x.ptype.clone()) == Some(PotentialType::Pe) {
                std::mem::swap(&mut a_text, &mut b_text);
                std::mem::swap(&mut a_kind, &mut b_kind);
                page = d.and_then(|x| def_page(q, x));
            }
            ConflictPiece {
                attribute,
                a: a_text,
                a_kind,
                b: b_text,
                b_kind,
                page,
            }
        }
        AttrConflict::Role { cp, role, def } => {
            let d = defs.get(*def);
            let defined = d
                .and_then(|x| x.ptype.clone())
                .unwrap_or(PotentialType::Undefined);
            let (cp_side, def_side) = (
                (cp_text(q, *cp), type_words(role)),
                d.map_or_else(
                    || (String::new(), TextArg::Plain(String::new())),
                    |x| (def_label(q, x), type_words(&defined)),
                ),
            );
            if zero_volt_and_pe(role, &defined) {
                let (zero, earth, page) = if *role == PotentialType::Pe {
                    (def_side, cp_side, cp_page(q, cp.function, cp.idx))
                } else {
                    (cp_side, def_side, d.and_then(|x| def_page(q, x)))
                };
                return ConflictPiece {
                    attribute: "conflict-earth",
                    a: zero.0,
                    a_kind: zero.1,
                    b: earth.0,
                    b_kind: earth.1,
                    page,
                };
            }
            ConflictPiece {
                attribute: "conflict-role",
                a: cp_side.0,
                a_kind: cp_side.1,
                b: def_side.0,
                b_kind: def_side.1,
                page: cp_page(q, cp.function, cp.idx),
            }
        }
        AttrConflict::Roles {
            first,
            applied,
            cp,
            role,
        } => {
            let earth = zero_volt_and_pe(role, applied);
            // The 0 V side first; else the other role's CP first, the applied role's second.
            let ((a, ra), (b, rb)) = if earth && *role == PotentialType::Pe {
                ((first, applied), (cp, role))
            } else {
                ((cp, role), (first, applied))
            };
            ConflictPiece {
                attribute: if earth { "conflict-earth" } else { "conflict-roles" },
                a: cp_text(q, *a),
                a_kind: type_words(ra),
                b: cp_text(q, *b),
                b_kind: type_words(rb),
                page: cp_page(q, b.function, b.idx),
            }
        }
        AttrConflict::Outputs { first, cp } => {
            let volts = |o: &ew_derive::OutputVoltage| volts_words(Some(o.voltage), o.ac_dc.as_ref());
            ConflictPiece {
                attribute: "conflict-voltage",
                a: cp_text(q, cp.0),
                a_kind: volts(&cp.1),
                b: cp_text(q, first.0),
                b_kind: volts(&first.1),
                page: cp_page(q, first.0.function, first.0.idx),
            }
        }
        AttrConflict::Defined { def, cp } => {
            let d = defs.get(*def);
            ConflictPiece {
                attribute: "conflict-voltage",
                a: cp_text(q, cp.0),
                a_kind: volts_words(Some(cp.1.voltage), cp.1.ac_dc.as_ref()),
                b: d.map(|x| def_label(q, x)).unwrap_or_default(),
                b_kind: d.map_or_else(
                    || TextArg::Plain(String::new()),
                    |x| def_attr_words(x, DefAttr::Voltage),
                ),
                page: d.and_then(|x| def_page(q, x)),
            }
        }
    }
}

/// Whether the member CPs of a potential (interruption points aside) carry both a 0 V role (`M` or `L-`) and the role
/// `PE`: a 0 V joined to PE.
fn zero_volt_meets_pe(q: &Q, p: PotentialId) -> bool {
    let part = potential_part(q, p);
    let Some(potential) = part.get(p) else {
        return false;
    };
    let (mut m, mut pe) = (false, false);
    for cp in &potential.cps {
        if potential.ips.binary_search(&cp.function).is_ok() {
            continue;
        }
        match cp_of(q, *cp).and_then(|c| c.potential_role) {
            Some(PotentialType::M | PotentialType::LMinus) => m = true,
            Some(PotentialType::Pe) => pe = true,
            _ => {}
        }
    }
    m && pe
}

// An endpoint as a command parameter (`{"cp": {"function", "idx"}}`, `{"junction": {"junction"}}`).
fn endpoint_param(e: EndpointKey) -> serde_json::Value {
    match e {
        EndpointKey::Cp(function, idx) => {
            serde_json::json!({"cp": {"function": function.to_string(), "idx": idx}})
        }
        EndpointKey::Junction(junction) => {
            serde_json::json!({"junction": {"junction": junction.to_string()}})
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-MFG-022

/// EW-MFG-022 "Wire part does not match the wire" (doc 15 §4.5.5): conflict, o r, warning, potential.
pub const WIRE_PART_MISMATCH: RuleMeta = RuleMeta {
    id: "EW-MFG-022",
    message: key!("rule-ew-mfg-022"),
    code: "140022",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-MFG-022: a wire whose part (the one its chain names: the wire, its potential's definition, the project default)
/// has a wire section that gives another cross-section in mm² or another colour than the wire's effective ones (doc 07
/// §2.5): a shop that cut by the part would cut the wrong one. A part without a wire section, or a wire without a size
/// or colour, is not judged on what is missing. One finding per wire, target the wire's carrier connection.
#[derive(Clone, Copy, Debug)]
pub struct WirePartMismatch;

impl Rule for WirePartMismatch {
    fn meta(&self) -> &'static RuleMeta {
        &WIRE_PART_MISMATCH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let parts = q.parts();
        let mut out = Vec::new();
        for (w, props) in owned_wires(q, p) {
            let Some(part) = props.wire_part.as_ref().map(|r| r.value.copy) else {
                continue;
            };
            let Some(copy) = parts.get(part) else { continue };
            let Some(section) = copy.item.sections.wire.as_ref() else {
                continue;
            };
            // By area, in whatever unit the wire's size is given; the message prints it as given (FT-2549).
            let size = props
                .csa
                .as_ref()
                .filter(|c| {
                    c.value
                        .area_mm2()
                        .is_some_and(|a| !Csa::same_area(a, section.csa))
                })
                .and_then(|c| csa_with_unit(&c.value));
            let colour = match (props.colour.as_ref().map(|c| &c.value), section.colour.as_ref()) {
                (Some(wire), Some(stock)) if wire != stock => Some(colour_text(wire)),
                _ => None,
            };
            let form = match (&size, &colour) {
                (Some(_), Some(_)) => "both",
                (Some(_), None) => "size",
                (None, Some(_)) => "colour",
                (None, None) => continue,
            };
            let text = wire_text(q, &w);
            out.push(
                Finding::new(
                    &WIRE_PART_MISMATCH,
                    [Target::new(Kind::Connection, w.id), Target::new(Kind::Part, part)],
                    "",
                    text.clone(),
                )
                .arg("wire", text)
                .arg("part", copy.item.part_number.as_str())
                .arg("form", form)
                .arg("csa", size.unwrap_or_default())
                .arg("colour", colour.unwrap_or_default()),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-MFG-023

/// EW-MFG-023 "No wire part for a wire" (doc 07 §2.5): completeness, o r, warning (in release too: a project made before
/// its stock had the colour releases as it did), project.
pub const NO_WIRE_PART: RuleMeta = RuleMeta {
    id: "EW-MFG-023",
    message: key!("rule-ew-mfg-023"),
    code: "140023",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-MFG-023: the wires the shop cuts whose size and colour no wire part of the workshop stock has, and that name no
/// part of their own ([`ew_derive::wires_without_part`]): the wire, cut and order lists name no part for them. One
/// finding for the project, its targets the wires; it names their sizes and colours. Its quick fix opens the stock; the
/// session gives it Add the generic stock where that has one of the wires.
#[derive(Clone, Copy, Debug)]
pub struct NoWirePart;

/// The mend of EW-MFG-023 where the generic stock has one of the wires.
pub fn add_generic_stock() -> QuickFix {
    QuickFix {
        label: text!("fix-add-generic-stock"),
        command: "workshop.add_generic".to_owned(),
        params: serde_json::json!({}),
    }
}

impl Rule for NoWirePart {
    fn meta(&self) -> &'static RuleMeta {
        &NO_WIRE_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        use super::system::{SHOWN_DEVICES, counted, one_or_many};
        if *scope != Scope::Project {
            return Vec::new();
        }
        let wires = ew_derive::wires_without_part(q);
        let mut kinds: Vec<String> = Vec::new();
        for (_, csa, colour) in &wires {
            let words = [csa_with_unit(csa), Some(colour_text(colour))];
            let kind = words.into_iter().flatten().collect::<Vec<_>>().join(" ");
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        if kinds.is_empty() {
            return Vec::new();
        }
        kinds.sort_by_key(|k| ew_mltext::natural_key(k));
        let more = kinds.len().saturating_sub(SHOWN_DEVICES);
        vec![
            Finding::new(
                &NO_WIRE_PART,
                wires.iter().map(|(w, ..)| Target::new(Kind::Connection, *w)),
                "wire-part",
                text!("word-the-project"),
            )
            .arg(
                "kinds",
                kinds
                    .into_iter()
                    .take(SHOWN_DEVICES)
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .arg("more", counted(more))
            .arg("count", one_or_many(wires.len()))
            .arg("n", wires.len().to_string())
            .with_fix(QuickFix {
                label: text!("fix-edit-stock"),
                command: "parts.stock".to_owned(),
                params: serde_json::json!({}),
            }),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-004, EW-POT-005: colour codes

/// EW-POT-004 "GNYE on a non-PE potential" (doc 15 §4.3): safety, o r, error, potential.
pub const GNYE_ON_NON_PE: RuleMeta = RuleMeta {
    id: "EW-POT-004",
    message: key!("rule-ew-pot-004"),
    code: "005004",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// Whether a colour is exactly the IEC code(s) `codes`.
fn colour_is(colour: Option<&ew_schema::ColourSpec>, codes: &[IecColour]) -> bool {
    colour.is_some_and(|c| {
        c.codes().len() == codes.len()
            && c.codes()
                .iter()
                .zip(codes)
                .all(|(a, b)| matches!(a, ColourCode::Iec(x) if x == b))
    })
}

/// The wires a potential reports about (its own, a bond wire by the potential that prints first), each with its
/// effective properties, in wire ID order.
fn owned_wires(q: &Q, p: PotentialId) -> Vec<(PhysicalWire, ew_derive::EffectiveProps)> {
    let wires = q.get::<PhysicalWiresOf>(p);
    let props = q.get::<ew_derive::WirePropsOf>(p);
    wires
        .wires
        .iter()
        .filter(|w| owns_wire(q, p, w))
        .filter_map(|w| props.wires.get(&w.id).map(|e| (w.clone(), e.clone())))
        .collect()
}

/// EW-POT-004: a wire whose effective colour is GNYE on a potential that is not PE or PEN (doc 08 §8.1, FR-CHK-031,
/// STD M-09). Bond wires are exempt (a 0 V–PE bond wire takes the bond colour). One finding per
/// wire, target the wire's carrier connection.
#[derive(Clone, Copy, Debug)]
pub struct GnyeOnNonPe;

impl Rule for GnyeOnNonPe {
    fn meta(&self) -> &'static RuleMeta {
        &GNYE_ON_NON_PE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let ptype = final_type(q, p);
        if matches!(ptype, Some(PotentialType::Pe | PotentialType::Pen)) {
            return Vec::new();
        }
        let name = potential_name(q, p);
        owned_wires(q, p)
            .into_iter()
            .filter(|(w, props)| {
                w.bond.is_none()
                    && colour_is(
                        props.colour.as_ref().map(|c| &c.value),
                        &[IecColour::Gn, IecColour::Ye],
                    )
            })
            .map(|(w, _)| {
                let text = wire_text(q, &w);
                Finding::new(
                    &GNYE_ON_NON_PE,
                    [Target::new(Kind::Connection, w.id)],
                    "",
                    text.clone(),
                )
                .arg("wire", text)
                .arg("potential", name.clone())
                .arg("typed", if ptype.is_some() { "yes" } else { "no" })
                .arg(
                    "type",
                    ptype.as_ref().map_or_else(|| TextArg::from(""), type_words),
                )
            })
            .collect()
    }
}

/// EW-POT-005 "BU on a non-N conductor" (doc 15 §4.3): conflict, o r, warning, potential.
pub const BU_ON_NON_N: RuleMeta = RuleMeta {
    id: "EW-POT-005",
    message: key!("rule-ew-pot-005"),
    code: "005005",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-005: a wire or core whose effective colour is exactly the IEC code BU (not a company code such as DBU) on a
/// potential that is not N, in a project that has an N potential (doc 08 §8.1, FR-CHK-031, STD M-10). One finding
/// per wire, target the carrier connection; a vendor cable's BU core on 0V is one, a pre-assembled cable's is not.
///
/// The rule judges a colour the project chose (an override, a core's conductor, a potential definition, a colour
/// profile row, the project default), not the program's built-in fallback (level 0 of doc 08 §4.1): the built-in
/// table gives BU to L+, L-, M and DC signals by EN 60204-1 13.2.4 (doc 08 §4.3) when the project has no colour of
/// its own, and a warning on the program's own default is not one the drafter chose.
#[derive(Clone, Copy, Debug)]
pub struct BuOnNonN;

impl Rule for BuOnNonN {
    fn meta(&self) -> &'static RuleMeta {
        &BU_ON_NON_N
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let ptype = final_type(q, p);
        if ptype == Some(PotentialType::N) {
            return Vec::new();
        }
        let wires: Vec<_> = owned_wires(q, p)
            .into_iter()
            .filter(|(w, props)| {
                let chosen = props
                    .colour
                    .as_ref()
                    .filter(|c| !matches!(c.source, ew_derive::PropSource::BuiltIn { .. }));
                // A pre-assembled cable's colours are its maker's (doc 08 §7.3): a sensor's blue is its 0 V.
                let makers = (w.core.and_then(|c| q.conductors().get(c)))
                    .is_some_and(|c| ew_derive::pre_assembled(q, c.cable));
                w.bond.is_none() && !makers && colour_is(chosen.map(|c| &c.value), &[IecColour::Bu])
            })
            .collect();
        if wires.is_empty() || !project_has_n(q) {
            return Vec::new();
        }
        let name = potential_name(q, p);
        wires
            .into_iter()
            .map(|(w, _)| {
                let text = wire_text(q, &w);
                Finding::new(
                    &BU_ON_NON_N,
                    [Target::new(Kind::Connection, w.id)],
                    "",
                    text.clone(),
                )
                .arg("wire", text)
                .arg("potential", name.clone())
                .arg(
                    "type",
                    ptype.as_ref().map_or_else(|| TextArg::from("none"), type_words),
                )
            })
            .collect()
    }
}

/// Whether a potential of the project has the final type N.
fn project_has_n(q: &Q) -> bool {
    q.get::<FlowBfs>(())
        .entries
        .values()
        .any(|e| e.ptype.as_ref().is_some_and(|t| t.value == PotentialType::N))
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-009

/// EW-POT-009 "Connection point without a wire" (doc 15 §4.3): completeness, o r, warning (unused: info), page.
pub const UNCONNECTED_CP: RuleMeta = RuleMeta {
    id: "EW-POT-009",
    message: key!("rule-ew-pot-009"),
    code: "005009",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Page,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-009: an electrical connection point of a placed function with no connection (doc 08 §8.2, FR-CHK-018,
/// D-23). Left out: interruption points; terminal CPs (strip statistics cover them); CPs of unplaced functions;
/// non-physical CPs; optional CPs (`CpDef.optional`); CPs of another discipline (fluid ports are EW-FL-001). A CP
/// counts as connected when a connection ends at it, or at the second clamp of the same point ([`joined_points`]: a
/// supply's `+1` and `+2`), or it is a node of the stitch graph (a bridge, a rail, a declared link joins it). A CP marked `unused` is an info. Each function is checked on the first page of its
/// representations (page order), so a function drawn twice is reported once; one finding per CP, target the
/// function, discriminator the CP index, shown on that page. Left out too: the pin of a PLC channel whose effective
/// state is spare, reserved or deactivated (doc 10 §3.2): the channel's state says that it stays unconnected; and the
/// pin of a channel a cylinder sensor is plugged into (doc 11 §3.4 rule 7): the plug is its connection. A pin with an
/// interruption point's unjoined CP within [`MARK_BESIDE_PIN_NM`] of it
/// on the page says so, and its quick fix joins the two instead of marking the pin not used (a mark dropped a
/// grid step beside a supply pin, and the fix offered was "Mark not used").
#[derive(Clone, Copy, Debug)]
pub struct UnconnectedCp;

/// How near (nm, along either axis) an interruption point's CP stands to a pin to be "right beside it": two steps of
/// the QET grid, and more than one of a 5 mm grid. The Interruption tool says the same of a point it places there.
pub const MARK_BESIDE_PIN_NM: i64 = 6_000_000;

/// The interruption points' CPs on `page` that no connection ends at: (name, CP, point).
fn unjoined_marks(q: &Q, page: Id<Page>) -> Vec<(String, CpRef, (i64, i64))> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for r in q.idx().reps_by_page(page) {
        let Some(rep) = q.reps().get(r) else {
            continue;
        };
        for &f in &rep.functions {
            let Some(FunctionKind::Ip(ip)) = q.functions().get(f).map(|x| &x.kind) else {
                continue;
            };
            if !seen.insert(f) {
                continue;
            }
            for c in q.get::<FunctionCps>(f).iter() {
                if q.idx().connections_at(EndpointKey::Cp(f, c.idx)).next().is_some() {
                    continue;
                }
                if let Some(at) = cp_point(q, f, c.idx, page) {
                    out.push((ip.name.to_string(), CpRef::new(f, c.idx), (at.x.0, at.y.0)));
                }
            }
        }
    }
    out
}

/// EW-POT-009's quick fix for a pin with a mark beside it: a wire from the pin to the mark's CP on `page`, drawn
/// unrouted (straight, or of no length where the two coincide).
fn join_mark(pin: CpRef, mark: CpRef, page: Id<Page>) -> QuickFix {
    let end = |c: CpRef| serde_json::json!({ "cp": { "function": c.function.to_string(), "idx": c.idx } });
    QuickFix {
        label: text!("fix-join-mark"),
        command: "connection.draw".to_owned(),
        params: serde_json::json!({
            "a": end(pin),
            "b": end(mark),
            "page": page.to_string(),
            "route": [],
        }),
    }
}

impl Rule for UnconnectedCp {
    fn meta(&self) -> &'static RuleMeta {
        &UNCONNECTED_CP
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Page(page) = *scope else {
            return Vec::new();
        };
        let order = q.get::<DrawnPageOrder>(());
        let position = |pg: Id<Page>| order.position(PageRef::Drawn(pg)).unwrap_or(usize::MAX);
        let mut functions: BTreeSet<Id<Function>> = BTreeSet::new();
        for r in q.idx().reps_by_page(page) {
            if let Some(rep) = q.reps().get(r) {
                functions.extend(rep.functions.iter().copied());
            }
        }
        let partition = q.get::<PotentialPartition>(());
        let marks = unjoined_marks(q, page);
        let mut out = Vec::new();
        for f in functions {
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            if matches!(function.kind, FunctionKind::Ip(_)) {
                continue;
            }
            // The function's home page: the first of its pages in page order.
            let home = q
                .idx()
                .reps_of_function(f)
                .filter_map(|r| q.reps().get(r).map(|x| x.page))
                .min_by_key(|pg| (position(*pg), *pg));
            if home != Some(page) {
                continue;
            }
            let terminal = function
                .device
                .and_then(|d| q.devices().get(d))
                .is_some_and(|d| d.aspects.terminal.is_some())
                || q.get::<FunctionLinksOf>(f).terminal_contact;
            if terminal {
                continue;
            }
            for c in q.get::<FunctionCps>(f).iter() {
                if !c.physical || c.optional || c.discipline != Discipline::Electrical {
                    continue;
                }
                let at = EndpointKey::Cp(f, c.idx);
                if q.idx().connections_at(at).next().is_some()
                    || partition.is_node(at)
                    || channel_pin_needs_no_wire(q, f, c.idx)
                    || (joined_points(q, CpRef::new(f, c.idx)).iter())
                        .any(|cp| q.idx().connections_at(cp.key()).next().is_some())
                {
                    continue;
                }
                let label = cp_label(q, CpRef::new(f, c.idx));
                let pin = PinWords::of(q, CpRef::new(f, c.idx));
                // A mark of a potential standing right beside the pin without joining it (not for a pin marked not
                // used, which stays free on purpose).
                let beside = cp_point(q, f, c.idx, page).filter(|_| !c.unused).and_then(|at| {
                    marks
                        .iter()
                        .map(|m| ((m.2.0 - at.x.0).abs().max((m.2.1 - at.y.0).abs()), m))
                        .filter(|(d, _)| *d <= MARK_BESIDE_PIN_NM)
                        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| natural_cmp(&a.1.0, &b.1.0)))
                        .map(|(_, m)| m)
                });
                let finding = pin
                    .args(Finding::new(
                        &UNCONNECTED_CP,
                        [Target::new(Kind::Function, f)],
                        c.idx.to_string(),
                        label.clone(),
                    ))
                    .arg("cp", label)
                    .arg("unused", if c.unused { "yes" } else { "no" })
                    .arg("near", if beside.is_some() { "yes" } else { "no" })
                    .arg("mark", beside.map_or("", |m| m.0.as_str()))
                    .on_page(page);
                out.push(if c.unused {
                    finding.with_severity(Severity::Info)
                } else if let Some(m) = beside {
                    // The mark beside it joins it: the fix offers that before Mark not used, the opposite of what
                    // the pin needs.
                    finding.with_fix(join_mark(CpRef::new(f, c.idx), m.1, page))
                } else {
                    // The message says "mark it unused": its quick fix does that.
                    match mark_unused(function, c.idx) {
                        Some(fix) => finding.with_fix(fix),
                        None => finding,
                    }
                });
            }
        }
        out
    }
}

/// EW-POT-009's quick fix: `fields.set` of the function's `cp_overrides` with CP `idx` marked unused, the other
/// overrides and the other members of its own kept. `None` when the overrides do not read as a list.
fn mark_unused(function: &Function, idx: u16) -> Option<QuickFix> {
    let mut overrides = match serde_json::to_value(&function.cp_overrides).ok()? {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Null => Vec::new(),
        _ => return None,
    };
    let at = |o: &serde_json::Value| o.get("idx").and_then(serde_json::Value::as_u64);
    match overrides.iter_mut().find(|o| at(o) == Some(u64::from(idx))) {
        Some(o) => o["unused"] = serde_json::Value::Bool(true),
        None => {
            overrides.push(serde_json::json!({ "idx": idx, "unused": true }));
            overrides.sort_by_key(at);
        }
    }
    Some(QuickFix {
        label: text!("fix-mark-cp-unused"),
        command: "fields.set".to_owned(),
        params: serde_json::json!({
            "kind": "function",
            "targets": [function.id.to_string()],
            "path": "cp_overrides",
            "value": overrides,
        }),
    })
}

/// Whether CP `idx` of `function` is the pin of a PLC channel that needs no wire there: one whose effective state (doc
/// 10 §3.2) says it is meant to stay unconnected (spare, reserved or deactivated), or one a cylinder sensor is plugged
/// into (its target the sensor's mark, doc 11 §3.4 rule 7). A channel whose typed target is anything else still wants
/// its wire.
fn channel_pin_needs_no_wire(q: &Q, function: Id<Function>, idx: u16) -> bool {
    q.get::<ChannelsByCp>(()).at_cp(function, idx).any(|channel| {
        q.table::<Channel>().get(channel).is_some_and(|c| {
            let plugged = c
                .target
                .and_then(|t| Some((t, q.functions().get(t)?.device?)))
                .is_some_and(|(t, sensor)| ew_derive::mark_function(q, sensor) == Some(t));
            plugged
                || q.get::<ChannelStates>(c.module).iter().any(|(id, state)| {
                    *id == channel
                        && matches!(
                            state,
                            EffectiveState::Spare | EffectiveState::Reserved | EffectiveState::Deactivated
                        )
                })
        })
    })
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-011, EW-POT-012, EW-POT-014: wire notes

/// EW-POT-011 "Junction feed ambiguous" (doc 15 §4.3): conflict, o, warning, potential.
pub const JUNCTION_FEED_AMBIGUOUS: RuleMeta = RuleMeta {
    id: "EW-POT-011",
    message: key!("rule-ew-pot-011"),
    code: "005011",
    kind: RuleKind::Conflict,
    modes: Modes::letters("o"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-011: the arm between two junctions feeds both or neither, or a source feeds a star without a
/// hub (doc 08 §3.2). One finding per note of the potential's physical wires; the discriminator is the
/// note's subject, an ID.
#[derive(Clone, Copy, Debug)]
pub struct JunctionFeedAmbiguous;

impl Rule for JunctionFeedAmbiguous {
    fn meta(&self) -> &'static RuleMeta {
        &JUNCTION_FEED_AMBIGUOUS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        match *scope {
            Scope::Potential(p) => wire_note_findings(q, &JUNCTION_FEED_AMBIGUOUS, p),
            _ => Vec::new(),
        }
    }
}

/// EW-POT-012 "Wires in a ring" (doc 15 §4.3): hygiene, o, warning, potential.
pub const RING_IN_DRAWING_GRAPH: RuleMeta = RuleMeta {
    id: "EW-POT-012",
    message: key!("rule-ew-pot-012"),
    code: "005012",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("o"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-012: the connections of a potential form a ring; the highest connection of the ring forms no
/// wire (doc 08 §3.8). One finding per note; the discriminator is the broken connection's ID.
#[derive(Clone, Copy, Debug)]
pub struct RingInDrawingGraph;

impl Rule for RingInDrawingGraph {
    fn meta(&self) -> &'static RuleMeta {
        &RING_IN_DRAWING_GRAPH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        match *scope {
            Scope::Potential(p) => wire_note_findings(q, &RING_IN_DRAWING_GRAPH, p),
            _ => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-013

/// EW-POT-013 "N switching" (doc 15 §4.3): safety, o r, error, potential.
pub const N_SWITCHING: RuleMeta = RuleMeta {
    id: "EW-POT-013",
    message: key!("rule-ew-pot-013"),
    code: "005013",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// The line types of the N-switching rule (doc 08 §8.2).
fn is_line(t: &PotentialType) -> bool {
    matches!(
        t,
        PotentialType::L | PotentialType::L1 | PotentialType::L2 | PotentialType::L3
    )
}

/// One opening pass-through pair of a function, oriented by the flow: the CPs and potentials upstream and
/// downstream.
#[derive(Clone, Copy, Debug)]
struct OpeningPair {
    up_idx: u16,
    down_idx: u16,
    up: PotentialId,
    down: PotentialId,
}

/// The opening pass-through pairs of `f` between two potentials, oriented by the flow (the downstream potential's
/// flow entry is reached over the pair); a pair the flow does not cross is left out.
fn opening_pairs(q: &Q, f: Id<Function>) -> Vec<OpeningPair> {
    let partition = q.get::<PotentialPartition>(());
    let flow = q.get::<FlowBfs>(());
    let mut out = Vec::new();
    for link in &q.get::<FunctionLinksOf>(f).declared {
        let ew_derive::DeclaredLink::PassThrough { a, b, opens: true } = *link else {
            continue;
        };
        let (Some(pa), Some(pb)) = (
            partition.potential_at(EndpointKey::Cp(f, a)).map(|p| p.id),
            partition.potential_at(EndpointKey::Cp(f, b)).map(|p| p.id),
        ) else {
            continue;
        };
        if pa == pb {
            continue;
        }
        let entered = |down: PotentialId, up: PotentialId, to: u16| {
            flow.entries
                .get(&down)
                .and_then(|e| e.upstream)
                .is_some_and(|u| u.function == f && u.from == up && u.to_idx == to)
        };
        if entered(pb, pa, b) {
            out.push(OpeningPair {
                up_idx: a,
                down_idx: b,
                up: pa,
                down: pb,
            });
        } else if entered(pa, pb, a) {
            out.push(OpeningPair {
                up_idx: b,
                down_idx: a,
                up: pb,
                down: pa,
            });
        }
    }
    out
}

/// EW-POT-013: an opening pass-through pair whose upstream potential is N (or PEN) without the associated L
/// (doc 08 §8.2, FR-CHK-019, D-13).
///
/// For each function with an opening pair whose upstream side (by the flow) is the potential `p` of type N or PEN:
/// it is accepted when the function also opens a pair whose upstream type is L, L1, L2 or L3, or that has no type
/// (a phase named on the page without a definition; its poles are one mechanism: a two- or four-pole breaker or
/// switch opens phase and neutral together, whatever its definition's `switches_n_with_l` says), or when another function of its device opens such a pair and the device's poles open
/// the line of every load the N pole feeds (a 1P+N breaker drawn as a phase pole and a neutral pole; not a relay
/// whose other contact switches another load's line); a neutral-isolating terminal (`n_isolation`) is an info; otherwise an
/// error. The loads are the devices with a CP in the downstream potential whose line CPs lie in a potential the
/// function does not switch, named in natural order. One finding per pair, target the function, discriminator
/// `pair:<up>-<down>` (the CP indices). There is no quick fix: the correct wiring is a human decision (▲U-11).
/// For example a thermostat that opens N while the lamp it switches stays on L.
#[derive(Clone, Copy, Debug)]
pub struct NSwitching;

impl Rule for NSwitching {
    fn meta(&self) -> &'static RuleMeta {
        &N_SWITCHING
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        if !matches!(final_type(q, p), Some(PotentialType::N | PotentialType::Pen)) {
            return Vec::new();
        }
        let part = potential_part(q, p);
        let Some(potential) = part.get(p) else {
            return Vec::new();
        };
        let functions: BTreeSet<Id<Function>> = potential.cps.iter().map(|c| c.function).collect();
        let mut out = Vec::new();
        for f in functions {
            let pairs = opening_pairs(q, f);
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            let flags = q.fndefs().get(function.def).map(|d| d.item.flags.clone());
            let isolating = flags.as_ref().is_some_and(|x| x.n_isolation);
            // A pole whose upstream is a line, or a conductor that carries no type at all (phases drawn with a
            // name only, no definition), opens the phase: only a type other than a line (N, PE, M…) says it is not.
            let line_pole = |pairs: &[OpeningPair]| {
                pairs
                    .iter()
                    .any(|x| final_type(q, x.up).as_ref().is_none_or(is_line))
            };
            let opens_line = line_pole(&pairs);
            // The poles of a device drawn as one function per pole (a 1P+N breaker's phase pole and neutral pole) are
            // one mechanism only where they open one circuit: when another function of the device opens a line, the
            // downstream potentials of all the device's opening pairs (a relay's other contact may switch another
            // load's line).
            let device_switched: Option<BTreeSet<PotentialId>> = function.device.and_then(|d| {
                let others: Vec<Vec<OpeningPair>> = q
                    .idx()
                    .functions_of_device(d)
                    .filter(|g| *g != f)
                    .map(|g| opening_pairs(q, g))
                    .collect();
                others.iter().any(|x| line_pole(x)).then(|| {
                    pairs
                        .iter()
                        .chain(others.iter().flatten())
                        .map(|x| x.down)
                        .collect()
                })
            });
            let switched: BTreeSet<PotentialId> = pairs.iter().map(|x| x.down).collect();
            let name = function
                .device
                .map_or_else(|| "?".to_owned(), |d| full_or_short(q, d));
            for pair in pairs.iter().filter(|x| x.up == p) {
                // A function that opens a line conductor as well switches the neutral with it: its poles are one
                // mechanism (a two- or four-pole breaker, a main switch), whether or not its definition says so. The
                // poles of other functions of its device excuse it only when no load of this pair stays on a line
                // they do not open.
                if opens_line
                    || device_switched
                        .as_ref()
                        .is_some_and(|s| stranded_loads(q, pair.down, function.device, s).is_empty())
                {
                    continue;
                }
                let (up, down) = (potential_name(q, pair.up), potential_name(q, pair.down));
                let discriminator = format!("pair:{}-{}", pair.up_idx, pair.down_idx);
                if isolating {
                    out.push(
                        Finding::new(
                            &N_SWITCHING,
                            [Target::new(Kind::Function, f)],
                            discriminator,
                            name.clone(),
                        )
                        .arg("form", "isolating")
                        .arg("device", name.clone())
                        .arg("from", up.clone())
                        .arg("to", down.clone())
                        .with_severity(Severity::Info),
                    );
                    continue;
                }
                let loads = stranded_loads(q, pair.down, function.device, &switched);
                let finding = Finding::new(
                    &N_SWITCHING,
                    [Target::new(Kind::Function, f)],
                    discriminator,
                    name.clone(),
                );
                // Several stranded loads as a list of their load and line, which each language words.
                let finding = match loads.as_slice() {
                    [] => finding.arg("loads", "none"),
                    [(load, line)] => finding
                        .arg("loads", "one")
                        .arg("load", load.clone())
                        .arg("line", line.clone()),
                    _ => finding.arg("loads", "many").arg(
                        "stranded",
                        ew_l10n::List::new(
                            loads
                                .iter()
                                .map(|(load, line)| {
                                    text!("word-stranded-load", load.clone(), line.clone()).into()
                                })
                                .collect(),
                            text!("join-semicolon"),
                            text!("join-semicolon"),
                        ),
                    ),
                };
                out.push(
                    finding
                        .arg("form", "switching")
                        .arg("device", name.clone())
                        .arg("from", up.to_string())
                        .arg("to", down.to_string()),
                );
            }
        }
        out
    }
}

/// A device's tag as a report prints it (`T55`, `-102F2`).
fn full_or_short(q: &Q, d: Id<Device>) -> String {
    q.get::<DeviceTag>(d)
        .as_ref()
        .as_ref()
        .map(|t| t.short())
        .unwrap_or_else(|| "?".to_owned())
}

/// The loads of an N-switching pair: every device (other than the switching one) with a CP in `down` whose
/// line-type CPs lie in a potential that the switching function does not switch (`switched`), as `(load, line)`
/// texts in natural order.
fn stranded_loads(
    q: &Q,
    down: PotentialId,
    switching: Option<Id<Device>>,
    switched: &BTreeSet<PotentialId>,
) -> Vec<(String, String)> {
    let partition = q.get::<PotentialPartition>(());
    let Some(potential) = partition.get(down) else {
        return Vec::new();
    };
    let devices: BTreeSet<Id<Device>> = potential
        .cps
        .iter()
        .filter_map(|c| q.functions().get(c.function).and_then(|f| f.device))
        .filter(|d| Some(*d) != switching)
        .filter(|d| q.devices().get(*d).is_some_and(|x| x.aspects.terminal.is_none()))
        .collect();
    let mut out: BTreeSet<(String, String)> = BTreeSet::new();
    for d in devices {
        for f in q.idx().functions_of_device(d) {
            for c in q.get::<FunctionCps>(f).iter() {
                let Some(line) = partition.potential_at(EndpointKey::Cp(f, c.idx)).map(|x| x.id) else {
                    continue;
                };
                if switched.contains(&line) || !final_type(q, line).as_ref().is_some_and(is_line) {
                    continue;
                }
                out.insert((full_or_short(q, d), potential_name(q, line)));
            }
        }
    }
    let mut out: Vec<(String, String)> = out.into_iter().collect();
    out.sort_by(|(a, x), (b, y)| {
        natural_cmp(a, b)
            .then_with(|| a.cmp(b))
            .then_with(|| natural_cmp(x, y))
            .then_with(|| x.cmp(y))
    });
    out
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-014

/// EW-POT-014 "Physical-wire conflict" (doc 15 §4.3): conflict, o r, error, potential.
pub const PHYSICAL_WIRE_CONFLICT: RuleMeta = RuleMeta {
    id: "EW-POT-014",
    message: key!("rule-ew-pot-014"),
    code: "005014",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-014: the constituents of one physical wire name different conductors or carry different
/// overrides (doc 08 §3.8); the carrier's value applies. One finding per note; the discriminator is the
/// wire's ID.
#[derive(Clone, Copy, Debug)]
pub struct PhysicalWireConflict;

impl Rule for PhysicalWireConflict {
    fn meta(&self) -> &'static RuleMeta {
        &PHYSICAL_WIRE_CONFLICT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        match *scope {
            Scope::Potential(p) => wire_note_findings(q, &PHYSICAL_WIRE_CONFLICT, p),
            _ => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-015

/// EW-POT-015 "Wire-number conflict" (doc 15 §4.3): conflict, o r, error, project.
pub const WIRE_NUMBER_CONFLICT: RuleMeta = RuleMeta {
    id: "EW-POT-015",
    message: key!("rule-ew-pot-015"),
    code: "005015",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-015: one printed wire number on two numbering units, or two numbers within one unit (doc 08 §5.3,
/// FR-NUM-019, FR-NUM-020). The numbering unit is the physical wire (`{page}.{counter}`), or the potential under the
/// per-potential scheme (`drawing.wire_numbering`), and a wire prints one number, so the rule checks the first half: a
/// label printed on two or more units is one finding, targets those wires' carrier connections (one wire of each
/// potential). The scheme gives unique labels per wire; a frozen number (FR-NUM-011) and two potentials of one name
/// can repeat one.
#[derive(Clone, Copy, Debug)]
pub struct WireNumberConflict;

impl Rule for WireNumberConflict {
    fn meta(&self) -> &'static RuleMeta {
        &WIRE_NUMBER_CONFLICT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let numbers = q.get::<WireNumbers>(());
        let printed = numbers
            .wires
            .iter()
            .filter_map(|w| w.number.as_ref().map(|n| (n.label.clone(), w)));
        if !q.get::<ew_derive::DrawingSettingsQ>(()).per_potential {
            let of_a_potential = numbers_by_potential(q);
            return (duplicate_numbers(printed.map(|(label, w)| (label, w.wire))).into_iter())
                .map(|f| match of_a_potential.contains(f.subject_english().as_str()) {
                    true => f.with_fix(QuickFix {
                        label: text!("fix-number-by-potential"),
                        command: "project.settings.set".to_owned(),
                        params: serde_json::json!({
                            "member": "drawing",
                            "value": { "wire_numbering": "per_potential" },
                        }),
                    }),
                    false => f,
                })
                .collect();
        }
        // Per potential the unit is the potential: its wires print one code, so one wire stands for each (label,
        // potential).
        let mut units: BTreeMap<(String, &[ew_derive::PotentialId]), Id<Connection>> = BTreeMap::new();
        for (label, w) in printed {
            units.entry((label, &w.potentials)).or_insert(w.wire);
        }
        duplicate_numbers(units.into_iter().map(|((label, _), wire)| (label, wire)))
    }
}

/// The numbers that two or more wires print, all of one potential, as QElectroTech numbers: the scheme by potential
/// takes them as they are (doc 08 §5.2), so EW-POT-015 and an import offer it. None under that scheme.
pub fn numbers_by_potential(q: &Q) -> BTreeSet<String> {
    if q.get::<ew_derive::DrawingSettingsQ>(()).per_potential {
        return BTreeSet::new();
    }
    let numbers = q.get::<WireNumbers>(());
    let mut of: BTreeMap<&str, Vec<&[ew_derive::PotentialId]>> = BTreeMap::new();
    for w in &numbers.wires {
        if let Some(n) = &w.number {
            of.entry(&n.label).or_default().push(&w.potentials);
        }
    }
    of.into_iter()
        .filter(|(_, on)| on.len() > 1 && !on[0].is_empty() && on.iter().all(|p| *p == on[0]))
        .map(|(label, _)| label.to_owned())
        .collect()
}

/// The EW-POT-015 findings of `(label, wire)` pairs: one per label on two or more wires, in label order.
pub(crate) fn duplicate_numbers(numbers: impl IntoIterator<Item = (String, Id<Connection>)>) -> Vec<Finding> {
    let mut by_label: BTreeMap<String, BTreeSet<Id<Connection>>> = BTreeMap::new();
    for (label, wire) in numbers {
        by_label.entry(label).or_default().insert(wire);
    }
    by_label
        .into_iter()
        .filter(|(_, wires)| wires.len() > 1)
        .map(|(label, wires)| {
            // The arguments of the rule's pattern.
            Finding::new(
                &WIRE_NUMBER_CONFLICT,
                wires.iter().map(|w| Target::new(Kind::Connection, *w)),
                "",
                label.clone(),
            )
            .arg("number", label.clone())
            .arg("count", wires.len().to_string())
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-016

/// EW-POT-016 "Redundant override" (doc 15 §4.3): hygiene, o, info, potential.
pub const REDUNDANT_OVERRIDE: RuleMeta = RuleMeta {
    id: "EW-POT-016",
    message: key!("rule-ew-pot-016"),
    code: "005016",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("o"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-016: a wire override (level 7, CDP) equal to the value below it in the inheritance chain (doc 08 §4.1,
/// §8.1, FR-CON-025, D-08): removing it changes nothing. One finding per wire and member (cross-section, colour,
/// wire part, insulation, function, shielded, twisted), target the connection that carries the override,
/// discriminator the member.
#[derive(Clone, Copy, Debug)]
pub struct RedundantOverride;

impl Rule for RedundantOverride {
    fn meta(&self) -> &'static RuleMeta {
        &REDUNDANT_OVERRIDE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (w, props) in owned_wires(q, p) {
            let o = &w.overrides;
            let any = o.csa.is_some()
                || o.colour.is_some()
                || o.wire_part.is_some()
                || o.insulation.is_some()
                || o.function.is_some()
                || o.flags.shielded
                || o.flags.twisted;
            if !any {
                continue;
            }
            let below = wire_props_below_overrides(q, p, &w);
            let s = &w.override_sources;
            let text = wire_text(q, &w);
            // Each redundant member, its source and its value (empty for a member without one).
            let mut redundant: Vec<(&str, Option<Id<Connection>>, String)> = Vec::new();
            let same = |a: Option<String>, b: Option<String>| a.is_some() && a == b;
            if o.csa.is_some() && props.csa.as_ref().map(|x| &x.value) == below.csa.as_ref().map(|x| &x.value)
            {
                // A cross-section says its unit (`1.5 mm²`, `AWG18`).
                let v = o.csa.as_ref().and_then(csa_with_unit).unwrap_or_default();
                redundant.push(("csa", s.csa, v));
            }
            if o.colour.is_some()
                && same(
                    props.colour.as_ref().map(|x| colour_text(&x.value)),
                    below.colour.as_ref().map(|x| colour_text(&x.value)),
                )
            {
                let v = o.colour.as_ref().map(colour_text).unwrap_or_default();
                redundant.push(("colour", s.colour, v));
            }
            if o.wire_part.is_some()
                && props.wire_part.as_ref().map(|x| &x.value) == below.wire_part.as_ref().map(|x| &x.value)
            {
                redundant.push(("wire_part", s.wire_part, String::new()));
            }
            if o.insulation.is_some()
                && props.insulation.as_ref().map(|x| &x.value) == below.insulation.as_ref().map(|x| &x.value)
            {
                redundant.push(("insulation", s.insulation, String::new()));
            }
            if o.function.is_some()
                && props.function.as_ref().map(|x| &x.value) == below.function.as_ref().map(|x| &x.value)
            {
                redundant.push(("function", s.function, String::new()));
            }
            if o.flags.shielded && below.shielded.as_ref().is_some_and(|x| x.value) {
                redundant.push(("shielded", s.shielded, String::new()));
            }
            if o.flags.twisted && below.twisted.as_ref().is_some_and(|x| x.value) {
                redundant.push(("twisted", s.twisted, String::new()));
            }
            for (member, source, value) in redundant {
                let at = source.unwrap_or(w.id);
                out.push(
                    Finding::new(
                        &REDUNDANT_OVERRIDE,
                        [Target::new(Kind::Connection, at)],
                        member,
                        text.clone(),
                    )
                    .arg("member", member)
                    .arg("value", value)
                    .arg("wire", text.clone()),
                );
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-017

/// EW-POT-017 "Two potential names" (doc 15 §4.3): hygiene, o r, warning, potential.
pub const TWO_POTENTIAL_NAMES: RuleMeta = RuleMeta {
    id: "EW-POT-017",
    message: key!("rule-ew-pot-017"),
    code: "005017",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-017: definitions with different names in one potential (doc 08 §3.5, FR-CON-012, D-24); the first in
/// natural order names the potential. Before, a derivation note only. One finding per potential, every
/// definition a target, keyed on the potential's identity, discriminator `names`, the names in natural order.
#[derive(Clone, Copy, Debug)]
pub struct TwoPotentialNames;

impl Rule for TwoPotentialNames {
    fn meta(&self) -> &'static RuleMeta {
        &TWO_POTENTIAL_NAMES
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p @ PotentialId::Def(_)) = *scope else {
            return Vec::new();
        };
        let part = potential_part(q, p);
        let Some(potential) = part.get(p) else {
            return Vec::new();
        };
        let defs = ranked_defs(q, potential);
        let mut names: Vec<String> = Vec::new();
        for (_, d) in &defs {
            let n = d.name.as_str().to_owned();
            if !names.contains(&n) {
                names.push(n);
            }
        }
        if names.len() < 2 {
            return Vec::new();
        }
        let pt = potential_targets(q, p);
        vec![
            pt.finding(&TWO_POTENTIAL_NAMES, &[], "names".to_owned(), names[0].clone())
                .arg("names", names.join(", "))
                .arg("first", names[0].clone()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-021

/// EW-POT-021 "Load not returned" (doc 15 §4.4): completeness, o r, warning, potential.
pub const LOAD_NOT_RETURNED: RuleMeta = RuleMeta {
    id: "EW-POT-021",
    message: key!("rule-ew-pot-021"),
    code: "005021",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// Whether a type is a protective or functional earth (PEN is a return conductor): an earth potential is never a
/// return path, so neither its CPs nor an earth potential count (EW-POT-007 checks PE continuity).
fn is_earth(t: &PotentialType) -> bool {
    matches!(t, PotentialType::Pe | PotentialType::Fe)
}

/// The CPs of a two-terminal load (a coil, a lamp, a heater): its physical electrical CPs without an earth role, when
/// there are exactly two; `None` for any other function and for a black box (a two-pin element an importer
/// could not read, a QElectroTech supply among them, is neither a load nor a source).
fn two_terminal(q: &Q, f: Id<Function>) -> Option<[u16; 2]> {
    if is_black_box(q, f) {
        return None;
    }
    let cps: Vec<u16> = q
        .get::<FunctionCps>(f)
        .iter()
        .filter(|c| {
            c.physical
                && c.discipline == Discipline::Electrical
                && !c.potential_role.as_ref().is_some_and(is_earth)
        })
        .map(|c| c.idx)
        .collect();
    match cps.as_slice() {
        [a, b] => Some([*a, *b]),
        _ => None,
    }
}

/// Whether a function is a black box: of that kind, or on a function definition of contact kind `black_box` (an
/// importer's element without function semantics).
fn is_black_box(q: &Q, f: Id<Function>) -> bool {
    q.functions().get(f).is_some_and(|x| {
        matches!(x.kind, FunctionKind::BlackBox)
            || q.fndefs()
                .get(x.def)
                .is_some_and(|d| d.item.contact_kind == ContactKind::BlackBox)
    })
}

/// Whether a function only passes a potential on: a terminal (its device's terminal aspect or a terminal contact).
fn is_terminal(q: &Q, f: Id<Function>) -> bool {
    q.functions()
        .get(f)
        .and_then(|x| x.device)
        .and_then(|d| q.devices().get(d))
        .is_some_and(|d| d.aspects.terminal.is_some())
        || q.get::<FunctionLinksOf>(f).terminal_contact
}

/// Whether the potential `p` has no source (EW-POT-021): the flow does not reach it (`potential_flow` distance ∞), its
/// type is not an earth, no member CP carries a potential role (the outputs of a supply, the return pin of a module,
/// as their CP data declares them), and every member other than an interruption point or a terminal is a two-terminal
/// load. A potential that holds a CP of any other function (a PLC module, a power supply, a switch, a black box) is not
/// judged: that function may be its source. At least one load must be on it.
fn sourceless(q: &Q, p: PotentialId) -> bool {
    let entry = q.get::<PotentialFlow>(p);
    let Some(entry) = entry.as_ref().as_ref() else {
        return false;
    };
    if entry.distance.is_some() || entry.ptype.as_ref().is_some_and(|a| is_earth(&a.value)) {
        return false;
    }
    let part = potential_part(q, p);
    let Some(potential) = part.get(p) else {
        return false;
    };
    let mut loads = 0usize;
    for m in &potential.cps {
        if potential.ips.binary_search(&m.function).is_ok() || is_terminal(q, m.function) {
            continue;
        }
        let cps = q.get::<FunctionCps>(m.function);
        if cps.iter().any(|c| c.idx == m.idx && c.potential_role.is_some()) {
            return false;
        }
        if !entry.loads.iter().any(|l| l.function == m.function) || two_terminal(q, m.function).is_none() {
            return false;
        }
        loads += 1;
    }
    loads > 0
}

/// The loads on `p`, as pairs of the CP on `p` and the potential of the other CP, where that one differs from `p`.
fn load_sides(q: &Q, p: PotentialId) -> Vec<(Id<Function>, u16, PotentialId)> {
    let part = potential_part(q, p);
    let Some(potential) = part.get(p) else {
        return Vec::new();
    };
    let functions: BTreeSet<Id<Function>> = potential.cps.iter().map(|c| c.function).collect();
    let mut out = Vec::new();
    for f in functions {
        let Some(cps) = two_terminal(q, f) else {
            continue;
        };
        for (here, there) in [(cps[0], cps[1]), (cps[1], cps[0])] {
            if !potential.cps.contains(&CpRef::new(f, here)) {
                continue;
            }
            if let Some(other) = potential_id_at(q, EndpointKey::Cp(f, there))
                && other != p
            {
                out.push((f, here, other));
            }
        }
    }
    out
}

/// Whether the sourceless `p` lies in a series chain of loads between two potentials that have a source (two
/// coils in series between + and −): the loads on `p`, and on the sourceless potentials they lead to, reach at least
/// two distinct potentials with a source on their other sides.
fn returned_in_series(q: &Q, p: PotentialId) -> bool {
    let mut seen = BTreeSet::from([p]);
    let mut queue = vec![p];
    let mut sources = BTreeSet::new();
    while let Some(at) = queue.pop() {
        for (_, _, other) in load_sides(q, at) {
            if !sourceless(q, other) {
                sources.insert(other);
            } else if seen.insert(other) {
                queue.push(other);
            }
        }
    }
    sources.len() >= 2
}

/// EW-POT-021: a load fed on one side whose other side reaches no source, an unreturned coil (doc 08 §3.6).
/// `scope` is a potential with no source (`sourceless`: unreached by the flow, no CP with a potential role, only
/// two-terminal loads besides terminals and interruption points), for example the A2 net of two valve coils that was
/// never linked to 0 V. Each two-terminal load on it whose other CP lies on a potential that has a source is reported
/// once, target the load function, discriminator the CP index on `scope`, subject the CP's label. A load whose two
/// sides both have no source is left out (not fed at all); an unconnected CP has no potential (EW-POT-009). A return
/// inside a module counts as returned: the module's declared link puts the CP in the module's potential, which holds
/// a module CP and so is not judged. The flow alone cannot decide this: a supply whose CP data declares no source
/// output (an imported black box) leaves its whole DC side unreached. A potential between loads in series
/// is returned through them when they lead to two distinct potentials with a source ([`returned_in_series`]).
#[derive(Clone, Copy, Debug)]
pub struct LoadNotReturned;

impl Rule for LoadNotReturned {
    fn meta(&self) -> &'static RuleMeta {
        &LOAD_NOT_RETURNED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        if !sourceless(q, p) || returned_in_series(q, p) {
            return Vec::new();
        }
        let name = potential_name(q, p);
        let mut out = Vec::new();
        for (f, here, other) in load_sides(q, p) {
            if sourceless(q, other) {
                continue;
            }
            let label = cp_label(q, CpRef::new(f, here));
            let pin = PinWords::of(q, CpRef::new(f, here));
            out.push(
                pin.args(Finding::new(
                    &LOAD_NOT_RETURNED,
                    [Target::new(Kind::Function, f)],
                    here.to_string(),
                    label.clone(),
                ))
                .arg("cp", label)
                .arg("potential", name.clone()),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-022

/// EW-POT-022 "Cross-section below its protection" (doc 15 §4.3): safety, o r, warning, potential.
pub const CSA_BELOW_PROTECTION: RuleMeta = RuleMeta {
    id: "EW-POT-022",
    message: key!("rule-ew-pot-022"),
    code: "005022",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-022: a wire whose cross-section set by hand (level 7, in any unit, by its area) is below what the rating of its protecting
/// device needs by the current table (doc 08 §4.2, §8.1): the size the derivation proposes for that rating
/// (`required_rating`, `csa_short_of`; a size below the table's first row falls short of a rating above that row's
/// current). A core takes its cable's size (EW-POT-024 checks that) and a bond wire no rating, so neither is checked
/// here. One finding per wire,
/// target the connection that carries the override, with the fix "Take the proposed size": the override goes where
/// the wire's size without it carries the rating, else it is set to the proposed size.
#[derive(Clone, Copy, Debug)]
pub struct CsaBelowProtection;

impl Rule for CsaBelowProtection {
    fn meta(&self) -> &'static RuleMeta {
        &CSA_BELOW_PROTECTION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (w, _) in owned_wires(q, p) {
            // A size set by hand in any unit, by its area (FT-2549).
            let Some(given) = w.overrides.csa.clone() else {
                continue;
            };
            let Some(size) = given.area_mm2() else {
                continue;
            };
            if w.core.is_some() {
                continue;
            }
            let Some((device, current)) = required_rating(q, p, &w) else {
                continue;
            };
            let Some(needed) = csa_short_of(size, current) else {
                continue;
            };
            let below = wire_props_below_overrides(q, p, &w);
            let carried = below
                .csa
                .as_ref()
                .and_then(|c| c.value.area_mm2())
                .is_some_and(|s| csa_short_of(s, current).is_none());
            let at = w.override_sources.csa.unwrap_or(w.id);
            let mm2 = |c: &Csa| csa_with_unit(c).unwrap_or_default();
            let size_text = mm2(&given);
            let needed_text = mm2(&needed);
            let tag = q
                .get::<DeviceTag>(device)
                .as_ref()
                .as_ref()
                .map(|t| t.short())
                .unwrap_or_else(|| "?".to_owned());
            let wire = wire_text(q, &w);
            let value = if carried {
                serde_json::Value::Null
            } else {
                serde_json::to_value(&needed).unwrap_or_default()
            };
            out.push(
                Finding::new(
                    &CSA_BELOW_PROTECTION,
                    [Target::new(Kind::Connection, at)],
                    "csa",
                    wire.clone(),
                )
                .arg("wire", wire)
                .arg("size", size_text)
                .arg("needed", needed_text)
                .arg("current", current.to_string())
                .arg("device", tag)
                .with_fix(QuickFix {
                    label: text!("fix-take-proposed-size"),
                    command: "fields.set".to_owned(),
                    params: serde_json::json!({
                        "kind": "connection",
                        "targets": [at.to_string()],
                        "path": "overrides.csa",
                        "value": value,
                    }),
                }),
            );
        }
        out
    }
}

/// EW-POT-023 "No supply" (doc 08 §14.5): completeness, o r, warning, project.
pub const NO_SUPPLY: RuleMeta = RuleMeta {
    id: "EW-POT-023",
    message: key!("rule-ew-pot-023"),
    code: "005023",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-POT-023: the protective devices and the sources (a power supply, a transformer) that have a wire and that no
/// supply reaches ([`UnfedDevices`]): their ratings size no wire. One finding for the project, its targets the devices,
/// in drawing order.
#[derive(Clone, Copy, Debug)]
pub struct NoSupply;

impl Rule for NoSupply {
    fn meta(&self) -> &'static RuleMeta {
        &NO_SUPPLY
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        use super::system::{SHOWN_DEVICES, counted, named, one_or_many};
        if *scope != Scope::Project {
            return Vec::new();
        }
        let unfed = q.get::<UnfedDevices>(());
        if unfed.is_empty() {
            return Vec::new();
        }
        let more = unfed.len().saturating_sub(SHOWN_DEVICES);
        let shown = unfed
            .iter()
            .take(SHOWN_DEVICES)
            .map(|u| full_tag(q, u.device, ew_derive::text::record(Kind::Device)));
        vec![
            Finding::new(
                &NO_SUPPLY,
                unfed.iter().map(|u| Target::new(Kind::Device, u.device)),
                "supply",
                text!("word-the-project"),
            )
            .arg("devices", named(shown, more))
            .arg("more", counted(more))
            .arg("count", one_or_many(unfed.len()))
            .with_fix(QuickFix {
                label: text!("fix-say-supply"),
                command: "supply.unfed".to_owned(),
                params: serde_json::json!({}),
            }),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_wire_numbers_are_one_finding_per_label() {
        let w = |n: u128| Id::<Connection>::from_uuid(ew_ids::Uuid::from_u128(n));
        let f = duplicate_numbers([
            ("101.2".to_owned(), w(2)),
            ("101.1".to_owned(), w(1)),
            ("101.2".to_owned(), w(3)),
            ("101.3".to_owned(), w(4)),
        ]);
        assert_eq!(f.len(), 1, "{f:#?}");
        assert_eq!(f[0].subject_english(), "101.2");
        assert_eq!(f[0].targets.len(), 2);
        assert_eq!(
            f[0].message(),
            "Wire number 101.2 is printed on 2 wires that are not one conductor"
        );
        // The finding's own arguments word it in Dutch.
        assert_eq!(
            crate::messages::render(&f[0], "nl-NL"),
            "Draadnummer 101.2 staat op 2 draden die niet één geleider zijn"
        );
        assert!(duplicate_numbers([("1.1".to_owned(), w(1)), ("1.1".to_owned(), w(1))]).is_empty());
    }
}
