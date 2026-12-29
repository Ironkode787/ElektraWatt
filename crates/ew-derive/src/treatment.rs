// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The treatment of a wire's ends (doc 13 §4): what the fitter puts on each end of a wire, by the rule table
//! [`TREATMENT_RULES`] over the end's clamp and the wire's conductor class, the pairing of two wires of one size on one
//! clamp into a twin ferrule (§4.3) and the part of each end from the workshop stock (§4.4), unless a person set the end
//! by hand (§4.5: `WireOverrides.end_a` or `end_b` of a connection of the wire's own, [`EndRecord::hand_at`]). [`treat`] fills
//! the ends of the records of `wire_record_set()`; [`clamp_conductors`] counts the conductors each clamp takes for
//! EW-POT-010.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use ew_ids::Id;
use ew_schema::{ClampType, Connection, EndOverride, Endpoint, FerruleRule, Part, TreatmentKind, TwoWires};
use ew_units::Dec3;

use crate::cps::{ClampData, FunctionCps};
use crate::nets::CpRef;
use crate::q::Q;
use crate::wire_record::WireRecord;
use crate::wires::{EndKind, PhysicalWire};

/// What the fitter puts on an end (doc 13 §2.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EndTreatment {
    /// A ferrule of the wire's size (mm²; `None` for a size in another unit or none).
    Ferrule {
        /// The size.
        csa: Option<Dec3>,
    },
    /// A twin ferrule, the wire's and its partner's of one size on one clamp (§4.3).
    TwinFerrule {
        /// The size.
        csa: Option<Dec3>,
        /// The partner wire (its ID); `None` for a twin ferrule set by hand that no second wire on the clamp shares.
        partner: Option<Id<Connection>>,
    },
    /// A ring lug, for a ring stud.
    RingLug,
    /// Nothing: the clamp takes the wire as it is.
    Bare,
    /// A connector's own contact, which comes with the connector.
    Connector,
    /// An end made outside the project (an external end, or an interruption point without a partner), or by its cable's
    /// maker ([`TreatedBy::Maker`]).
    External,
    /// The table cannot decide: the end cannot be made as drawn (EW-MFG-008).
    Unknown {
        /// Why.
        reason: Undecided,
    },
}

/// Why the rule table cannot decide an end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Undecided {
    /// A fine-stranded wire into an insulation-displacement clamp (row 3).
    FineIntoIdc,
    /// A fine-stranded wire with no known cross-section (e.g. a cable core whose part states none): no ferrule is
    /// proposed without a size, and the consumables count the end in a row that says so.
    NoCrossSection,
}

/// Who decided an end's treatment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreatedBy {
    /// A row of [`TREATMENT_RULES`] (its number), under the assumptions it made; the pairing of §4.3 keeps the row.
    Rule {
        /// The row's number (1 …).
        row: u8,
        /// What it assumed.
        assumed: Assumed,
    },
    /// A person, by hand (doc 13 §4.5).
    Hand,
    /// Nothing decides it: the end is made outside the project.
    Outside,
    /// The cable's maker made it: a pre-assembled cable's end at the device it belongs to (doc 08 §7.3).
    Maker,
}

/// The assumptions a rule made for an end (doc 13 §4.2), said in Properties.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Assumed {
    /// The wire's conductor class: no wire part names it, taken as fine-stranded.
    pub class: bool,
    /// The clamp's kind: its part names none, taken as a screw or spring clamp.
    pub clamp: bool,
}

/// The clamps a row of the rule table matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClampMatch {
    /// A connector's pin.
    Plug,
    /// A ring stud.
    RingStud,
    /// An insulation-displacement clamp.
    Idc,
    /// A spring or push-in clamp.
    SpringOrPushIn,
    /// A screw, spring or push-in clamp, or one whose kind is not known.
    Other,
}

/// The conductors a row of the rule table matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConductorMatch {
    /// Any.
    Any,
    /// Fine-stranded: IEC 60228 class 5 or 6, or no class named.
    Fine,
    /// Solid or stranded: class 1 or 2.
    SolidOrStranded,
    /// A cable's shield.
    Shield,
}

/// What a row of the rule table gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RuleGives {
    /// A connector's own contact.
    Connector,
    /// A ring lug.
    RingLug,
    /// Undecided.
    Unknown(Undecided),
    /// Nothing.
    Bare,
    /// A ferrule of the wire's size, or a twin ferrule by the pairing.
    Ferrule,
}

/// One row of the rule table (doc 13 §4.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TreatmentRule {
    /// The row's number.
    pub row: u8,
    /// The clamps it matches.
    pub clamp: ClampMatch,
    /// The conductors it matches.
    pub conductor: ConductorMatch,
    /// Whether it applies only where the shop sets "not into spring or push-in clamps".
    pub not_into_spring_clamps: bool,
    /// What it gives.
    pub gives: RuleGives,
    /// Its source, as doc 13 §4.2 cites it.
    pub source: &'static str,
    /// Whether a panel builder has confirmed it against his shop's practice: no row is yet (FR-CHK-046).
    pub verified: bool,
}

/// The rule table (doc 13 §4.2): the first row that matches an end gives its treatment.
pub const TREATMENT_RULES: [TreatmentRule; 8] = [
    TreatmentRule {
        row: 1,
        clamp: ClampMatch::Plug,
        conductor: ConductorMatch::Any,
        not_into_spring_clamps: false,
        gives: RuleGives::Connector,
        source: "the clamp is a contact, not a clamp",
        verified: false,
    },
    TreatmentRule {
        row: 2,
        clamp: ClampMatch::RingStud,
        conductor: ConductorMatch::Any,
        not_into_spring_clamps: false,
        gives: RuleGives::RingLug,
        source: "a stud takes a closed lug (DIN 46234 ring lugs, verify)",
        verified: false,
    },
    TreatmentRule {
        row: 3,
        clamp: ClampMatch::Idc,
        conductor: ConductorMatch::Fine,
        not_into_spring_clamps: false,
        gives: RuleGives::Unknown(Undecided::FineIntoIdc),
        source: "IDC clamps take solid and stranded conductors only",
        verified: false,
    },
    TreatmentRule {
        row: 4,
        clamp: ClampMatch::Idc,
        conductor: ConductorMatch::SolidOrStranded,
        not_into_spring_clamps: false,
        gives: RuleGives::Bare,
        source: "IDC clamps take solid and stranded conductors only",
        verified: false,
    },
    TreatmentRule {
        row: 5,
        clamp: ClampMatch::Other,
        conductor: ConductorMatch::Shield,
        not_into_spring_clamps: false,
        gives: RuleGives::Bare,
        source: "this program's shop rule: a shield's end is bare, under its clamp or twisted and sleeved by hand; no \
                 ferrule is counted for it",
        verified: false,
    },
    TreatmentRule {
        row: 6,
        clamp: ClampMatch::SpringOrPushIn,
        conductor: ConductorMatch::Fine,
        not_into_spring_clamps: true,
        gives: RuleGives::Bare,
        source: "the clamp holds fine strands itself (its maker's data)",
        verified: false,
    },
    TreatmentRule {
        row: 7,
        clamp: ClampMatch::Other,
        conductor: ConductorMatch::Fine,
        not_into_spring_clamps: false,
        gives: RuleGives::Ferrule,
        source: "DIN 46228 ferrules; EN 60204-1 13.1.1 (verify the clause): the strands held together",
        verified: false,
    },
    TreatmentRule {
        row: 8,
        clamp: ClampMatch::Other,
        conductor: ConductorMatch::SolidOrStranded,
        not_into_spring_clamps: false,
        gives: RuleGives::Bare,
        source: "a clamp takes them without a sleeve (IEC 60999-1, verify)",
        verified: false,
    },
];

/// The row of the rule table that decides an end on a clamp of `clamp` (its part's data, `None` where it names
/// none) for a wire of conductor class `class` (`None`: none named), a cable's shield where `shield`, under the shop's
/// ferrule rule.
pub fn rule_for(
    clamp: Option<&ClampData>,
    class: Option<u8>,
    shield: bool,
    ferrules: &FerruleRule,
) -> (&'static TreatmentRule, Assumed) {
    let kind = clamp.and_then(|c| c.kind.as_ref());
    let solid = matches!(class, Some(1 | 2));
    let not_into_spring = *ferrules == FerruleRule::NotIntoSpringClamps;
    let rule = TREATMENT_RULES
        .iter()
        .find(|r| {
            let clamp_ok = match r.clamp {
                ClampMatch::Plug => kind == Some(&ClampType::Plug),
                ClampMatch::RingStud => kind == Some(&ClampType::RingStud),
                ClampMatch::Idc => kind == Some(&ClampType::Idc),
                ClampMatch::SpringOrPushIn => matches!(kind, Some(ClampType::Spring | ClampType::PushIn)),
                ClampMatch::Other => true,
            };
            let conductor_ok = match r.conductor {
                ConductorMatch::Any => true,
                ConductorMatch::Fine => !solid,
                ConductorMatch::SolidOrStranded => solid,
                ConductorMatch::Shield => shield,
            };
            clamp_ok && conductor_ok && (!r.not_into_spring_clamps || not_into_spring)
        })
        .unwrap_or(&TREATMENT_RULES[TREATMENT_RULES.len() - 1]);
    let assumed = Assumed {
        class: class.is_none() && !matches!(rule.conductor, ConductorMatch::Any | ConductorMatch::Shield),
        clamp: kind.is_none() && rule.clamp == ClampMatch::Other,
    };
    (rule, assumed)
}

/// The wire's area in mm², in whatever unit its size is given ([`Csa::area_mm2`]).
fn mm2(r: &WireRecord) -> Option<Dec3> {
    r.csa.as_ref().and_then(|c| c.value.area_mm2())
}

/// The clamp data of a CP.
pub(crate) fn clamp_of(q: &Q, cp: CpRef) -> Option<ClampData> {
    q.get::<FunctionCps>(cp.function)
        .iter()
        .find(|c| c.idx == cp.idx)
        .and_then(|c| c.clamp_data.clone())
}

/// Fills the treatment, the part and who decided it of every end of `records` (doc 13 §4): the rule table per end, then
/// the pairing per clamp (§4.3), then the part from the workshop stock (§4.4).
pub(crate) fn treat(q: &Q, records: &mut [WireRecord]) {
    let mut hands: Vec<[Option<EndOverride>; 2]> = Vec::with_capacity(records.len());
    for r in records.iter_mut() {
        let held = crate::own_values::hand_ends(q, &r.wire);
        let mut hand: [Option<EndOverride>; 2] = [None, None];
        for (i, h) in held.into_iter().enumerate() {
            r.ends[i].hand_at = h.as_ref().map(|h| h.at);
            hand[i] = h.and_then(|h| h.value);
        }
        hands.push(hand);
    }
    let project = q.project();
    let workshop = &project.settings.workshop;
    let parts = q.parts();
    let class_of = |r: &WireRecord| {
        r.wire_part
            .as_ref()
            .and_then(|p| parts.get(p.copy))
            .and_then(|c| c.item.sections.wire.as_ref())
            .and_then(|w| w.class)
    };
    let mut clamps: BTreeMap<CpRef, Option<ClampData>> = BTreeMap::new();
    for (n, r) in records.iter_mut().enumerate() {
        // A wire that is not laid has no end anybody makes, and so no place in a twin.
        if !r.laid() {
            continue;
        }
        let csa = mm2(r);
        let class = class_of(r);
        let core = r.wire.core.and_then(|c| q.conductors().get(c));
        let wire_ends = r.wire.ends;
        for (i, end) in wire_ends.iter().enumerate() {
            let by_hand = hands[n][i].as_ref().and_then(|o| match o.treatment.as_ref()? {
                TreatmentKind::Ferrule => Some(EndTreatment::Ferrule { csa }),
                TreatmentKind::TwinFerrule => Some(EndTreatment::TwinFerrule { csa, partner: None }),
                TreatmentKind::RingLug => Some(EndTreatment::RingLug),
                TreatmentKind::Bare => Some(EndTreatment::Bare),
                TreatmentKind::Unknown(_) => None,
            });
            let (treatment, by) = if let Some(t) = by_hand {
                (t, TreatedBy::Hand)
            } else if crate::lead::makers_end(q, core.map(|c| c.cable), end) {
                (EndTreatment::External, TreatedBy::Maker)
            } else if end.kind == EndKind::Device {
                let clamp = clamps.entry(end.cp).or_insert_with(|| clamp_of(q, end.cp));
                let shield = core.is_some_and(|c| c.shield);
                let (rule, assumed) = rule_for(clamp.as_ref(), class, shield, &workshop.ferrules);
                let treatment = match rule.gives {
                    RuleGives::Connector => EndTreatment::Connector,
                    RuleGives::RingLug => EndTreatment::RingLug,
                    RuleGives::Unknown(reason) => EndTreatment::Unknown { reason },
                    RuleGives::Bare => EndTreatment::Bare,
                    RuleGives::Ferrule => match csa {
                        Some(_) => EndTreatment::Ferrule { csa },
                        None => EndTreatment::Unknown {
                            reason: Undecided::NoCrossSection,
                        },
                    },
                };
                (
                    treatment,
                    TreatedBy::Rule {
                        row: rule.row,
                        assumed,
                    },
                )
            } else {
                (EndTreatment::External, TreatedBy::Outside)
            };
            r.ends[i].treatment = treatment;
            r.ends[i].treated_by = by;
        }
    }
    pair(records, &clamps, &workshop.two_wires);
    for (r, hand) in records.iter_mut().zip(&hands).filter(|(r, _)| r.laid()) {
        let csa = mm2(r);
        for (i, h) in hand.iter().enumerate() {
            let by_hand = h.as_ref().and_then(|o| o.part.as_ref()).map(|p| p.copy);
            r.ends[i].part_by_hand = by_hand.is_some();
            r.ends[i].part = by_hand.or_else(|| stock_part(q, &r.ends[i].treatment, csa));
        }
    }
}

/// The end of `wire` (0 its From end, 1 its To end) that its constituent `k` leads to through its endpoint `a` (`via_a`)
/// or `b`: the end the connection lands on itself, else the end on the side the path enters it from ([`from_side`]).
/// What `end_a` and `end_b` of a connection mean: the wire's end reached through that endpoint, whichever way round the
/// wire reads.
pub fn end_through(q: &Q, wire: &PhysicalWire, k: usize, via_a: bool) -> Option<usize> {
    let conns = q.connections();
    let at = |j: usize| -> Option<(Endpoint, Endpoint)> {
        let c = conns.get(*wire.constituents.get(j)?)?;
        Some((c.a.clone(), c.b.clone()))
    };
    let (a, b) = at(k)?;
    let (near, far) = if via_a { (a, b) } else { (b, a) };
    let cp = |e: usize| Endpoint::Cp(wire.ends[e].cp.function, wire.ends[e].cp.idx);
    for e in 0..2 {
        if near == cp(e) && far != cp(e) {
            return Some(e);
        }
    }
    for e in 0..2 {
        if far == cp(e) && near != cp(e) {
            return Some(1 - e);
        }
    }
    // The end the constituents run from: the one the first lands on, else the one the last does not (an end beyond a
    // pair of interruption points is landed on by no constituent; an end on a device always is).
    let last = wire.constituents.len().checked_sub(1)?;
    let lands = |j: usize, e: usize| at(j).is_some_and(|(x, y)| x == cp(e) || y == cp(e));
    let start = (0..2)
        .find(|e| lands(0, *e))
        .or_else(|| (0..2).find(|e| lands(last, *e)).map(|e| 1 - e))?;
    let a_first = from_side(&at, [cp(start), cp(1 - start)], &wire.ips, k)?;
    Some(if a_first == via_a { start } else { 1 - start })
}

/// Whether a path from `ends[0]` to `ends[1]` through constituents `at(0)`, `at(1)` … (their endpoints), passing the
/// interruption points `ips` in path order, enters its constituent `k` through its endpoint `a`, walked from `ends[0]`: a
/// constituent is entered through the endpoint the one before it left by, else it leaves through the endpoint it shares
/// with the next one, else (the last) through the one `ends[1]` is, else (between two pairs of interruption points)
/// through the point the path passes later. The path need not start on an endpoint of its first constituent: a wire that
/// ends open, or outside the project, at an interruption point whose partner it runs from starts at that point, across
/// the pair. `None` where none of these tells.
fn from_side(
    at: &dyn Fn(usize) -> Option<(Endpoint, Endpoint)>,
    ends: [Endpoint; 2],
    ips: &[Id<ew_schema::Function>],
    k: usize,
) -> Option<bool> {
    let passed = |p: &Endpoint| match p {
        Endpoint::Cp(f, _) => ips.iter().position(|x| x == f),
        _ => None,
    };
    let [first, end] = ends;
    let mut came: Option<Endpoint> = Some(first);
    let mut last = k;
    while at(last + 1).is_some() {
        last += 1;
    }
    let mut side = None;
    for j in 0..=k {
        let (a, b) = at(j)?;
        let next = (j < last).then(|| at(j + 1)).flatten();
        let shares = |p: &Endpoint| next.as_ref().is_some_and(|(x, y)| x == p || y == p);
        side = if came.as_ref() == Some(&a) {
            Some(true)
        } else if came.as_ref() == Some(&b) {
            Some(false)
        } else if next.is_some() && shares(&b) != shares(&a) {
            Some(shares(&b))
        } else if j == last && (a == end) != (b == end) {
            Some(b == end)
        } else {
            match (passed(&a), passed(&b)) {
                (Some(x), Some(y)) if x != y => Some(x < y),
                _ => None,
            }
        };
        came = side.map(|a_first| if a_first { b.clone() } else { a.clone() });
    }
    side
}

/// The pairing of doc 13 §4.3: on every CP two or more ferrule ends the rule decided land on, sorted by size (largest
/// first), number, wire ID, pairs of one size into twin ferrules, greedily, where the clamp takes a twin ferrule (or its
/// part does not say) and the shop's `two_wires` is a twin ferrule. An end set by hand takes no part in it; two twin
/// ferrules set by hand on one clamp pair with each other, in the same order, whatever the shop's setting and whether
/// the shop or the site makes them: the rule decides only what nobody set.
fn pair(records: &mut [WireRecord], clamps: &BTreeMap<CpRef, Option<ClampData>>, two_wires: &TwoWires) {
    let mut by_rule: BTreeMap<CpRef, Vec<(usize, usize)>> = BTreeMap::new();
    let mut by_hand: BTreeMap<CpRef, Vec<(usize, usize)>> = BTreeMap::new();
    for (n, r) in records.iter().enumerate() {
        for (i, end) in r.wire.ends.iter().enumerate() {
            match (&r.ends[i].treatment, r.ends[i].treated_by) {
                (EndTreatment::Ferrule { .. }, TreatedBy::Rule { .. }) => {
                    by_rule.entry(end.cp).or_default().push((n, i))
                }
                (EndTreatment::TwinFerrule { .. }, TreatedBy::Hand) => {
                    by_hand.entry(end.cp).or_default().push((n, i))
                }
                _ => {}
            }
        }
    }
    if *two_wires == TwoWires::TwinFerrule {
        for (cp, ends) in by_rule {
            let twin = !clamps
                .get(&cp)
                .is_some_and(|c| c.as_ref().is_some_and(|c| !c.twin_ferrule));
            if twin {
                pair_in_order(records, ends, true);
            }
        }
    }
    for ends in by_hand.into_values() {
        pair_in_order(records, ends, false);
    }
}

/// Pairs the ends `ends` (record, end) of one clamp in the order of §4.3, each pair of one size into a twin ferrule.
/// Where `site_apart` (the rule's pairing, not the hand's): a wire the shop makes with one, and a wire made on site (a
/// field wire) with one; a shop wire's end that is left with a field wire of its size beside it names that wire, which
/// joins the clamp on site.
fn pair_in_order(records: &mut [WireRecord], mut ends: Vec<(usize, usize)>, site_apart: bool) {
    if ends.len() < 2 {
        return;
    }
    ends.sort_by(|a, b| {
        let (ra, rb) = (&records[a.0], &records[b.0]);
        mm2(rb)
            .cmp(&mm2(ra))
            .then_with(|| natural(ra.number.as_deref(), rb.number.as_deref()))
            .then_with(|| ra.wire.id.cmp(&rb.wire.id))
    });
    let mut taken = vec![false; ends.len()];
    for x in 0..ends.len() {
        if taken[x] {
            continue;
        }
        let size = mm2(&records[ends[x].0]);
        let field = records[ends[x].0].flags.field;
        let Some(y) = (x + 1..ends.len()).find(|y| {
            !taken[*y]
                && size.is_some()
                && mm2(&records[ends[*y].0]) == size
                && (!site_apart || records[ends[*y].0].flags.field == field)
        }) else {
            continue;
        };
        taken[x] = true;
        taken[y] = true;
        let (a, b) = (ends[x], ends[y]);
        let (ida, idb) = (records[a.0].wire.id, records[b.0].wire.id);
        records[a.0].ends[a.1].treatment = EndTreatment::TwinFerrule {
            csa: size,
            partner: Some(idb),
        };
        records[b.0].ends[b.1].treatment = EndTreatment::TwinFerrule {
            csa: size,
            partner: Some(ida),
        };
    }
    // A shop wire's end left alone beside a field wire's of its size: the field wire joins the clamp on site.
    for x in (0..ends.len()).filter(|x| site_apart && !taken[*x]) {
        let (shop, size) = (&records[ends[x].0], mm2(&records[ends[x].0]));
        if shop.flags.field || size.is_none() {
            continue;
        }
        let joins = (0..ends.len())
            .filter(|y| !taken[*y] && records[ends[*y].0].flags.field && mm2(&records[ends[*y].0]) == size)
            .map(|y| records[ends[y].0].wire.id)
            .next();
        records[ends[x].0].ends[ends[x].1].joined_on_site = joins;
    }
}

/// Two wire numbers in natural order, a wire without one last.
fn natural(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => ew_mltext::natural_key(a).cmp(&ew_mltext::natural_key(b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The part of an end (doc 13 §4.4): a ferrule end the first stock ferrule without a stud that holds its size and is a
/// twin ferrule for a twin one and not for a single one; a ring lug the first stock ferrule part with a stud whose
/// range holds the wire's size; else none.
pub fn stock_part(q: &Q, treatment: &EndTreatment, csa: Option<Dec3>) -> Option<Id<Part>> {
    let (twin, stud) = match treatment {
        EndTreatment::Ferrule { .. } => (false, false),
        EndTreatment::TwinFerrule { .. } => (true, false),
        EndTreatment::RingLug => (false, true),
        _ => return None,
    };
    let csa = csa?;
    let parts = q.parts();
    q.project()
        .settings
        .workshop
        .stock
        .iter()
        .map(|r| r.copy)
        .find(|id| {
            parts
                .get(*id)
                .and_then(|c| c.item.sections.ferrule.as_ref())
                .is_some_and(|f| {
                    f.stud.is_some() == stud
                        && (stud || f.twin == twin)
                        && ew_schema::Csa::area_in(csa, Some(f.csa_min), Some(f.csa_max))
                })
        })
}

/// The conductors each clamp takes (doc 13 §4.3): the wire ends that land on it, a twin ferrule's two wires counted
/// once (a twin ferrule no second wire shares as one), and a shop wire's end with the field wire that joins it on site
/// counted once too, as their twin was before rule 3 kept them apart, so that a project releases as it did; what
/// EW-POT-010 compares with the clamp's maximum.
pub fn clamp_conductors(records: &[WireRecord]) -> BTreeMap<CpRef, usize> {
    let mut out: BTreeMap<CpRef, (usize, usize, usize)> = BTreeMap::new();
    for r in records.iter().filter(|r| r.laid()) {
        for (i, end) in r.wire.ends.iter().enumerate() {
            if end.kind != EndKind::Device {
                continue;
            }
            let e = out.entry(end.cp).or_default();
            match r.ends[i].treatment {
                EndTreatment::TwinFerrule { partner: Some(_), .. } => e.1 += 1,
                _ => e.0 += 1,
            }
            if r.ends[i].joined_on_site.is_some() {
                e.2 += 1;
            }
        }
    }
    out.into_iter()
        .map(|(cp, (single, twin, joined))| (cp, single.saturating_sub(joined) + twin.div_ceil(2)))
        .collect()
}

/// The connection of `wire` that lands on its end `end` (0 the From end, 1 the To end) and whether it lands there by its
/// endpoint `a`: where an end set by hand is stored (doc 13 §2.3: in `end_a` when that connection's endpoint `a` is the
/// wire's end, else in `end_b`), and what a finding about the end targets.
pub fn end_connection(q: &Q, wire: &PhysicalWire, end: usize) -> Option<(Id<Connection>, bool)> {
    let cp = wire.ends.get(end)?.cp;
    let at = Endpoint::Cp(cp.function, cp.idx);
    let conns = q.connections();
    wire.constituents.iter().find_map(|c| {
        let row = conns.get(*c)?;
        if row.a == at {
            Some((*c, true))
        } else if row.b == at {
            Some((*c, false))
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clamp(kind: ClampType) -> ClampData {
        ClampData {
            kind: Some(kind),
            csa: (None, None),
            max_conductors: None,
            twin_ferrule: false,
        }
    }

    /// A case of the table: the clamp, the class, the shop's ferrule rule, the row that decides and what it assumes.
    type Case<'a> = (Option<ClampData>, Option<u8>, &'a FerruleRule, u8, Assumed);

    /// Each row of the table decides its own case, and says what it assumed.
    #[test]
    fn each_row_of_the_rule_table_decides_its_case() {
        let every = FerruleRule::EveryFineStrandedEnd;
        let spring = FerruleRule::NotIntoSpringClamps;
        let cases: [Case<'_>; 9] = [
            (
                Some(clamp(ClampType::Plug)),
                Some(5),
                &every,
                1,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::RingStud)),
                None,
                &every,
                2,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::Idc)),
                Some(5),
                &every,
                3,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::Idc)),
                Some(1),
                &every,
                4,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::PushIn)),
                Some(6),
                &spring,
                6,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::PushIn)),
                Some(6),
                &every,
                7,
                Assumed::default(),
            ),
            (
                Some(clamp(ClampType::Screw)),
                None,
                &every,
                7,
                Assumed {
                    class: true,
                    clamp: false,
                },
            ),
            (
                None,
                Some(2),
                &every,
                8,
                Assumed {
                    class: false,
                    clamp: true,
                },
            ),
            (
                None,
                None,
                &spring,
                7,
                Assumed {
                    class: true,
                    clamp: true,
                },
            ),
        ];
        for (clamp, class, rule, row, assumed) in cases {
            let (r, a) = rule_for(clamp.as_ref(), class, false, rule);
            assert_eq!((r.row, a), (row, assumed), "{clamp:?} class {class:?} {rule:?}");
        }
        // A cable's shield takes no ferrule on any clamp that would give a fine-stranded core one; a connector's pin and
        // a ring stud decide it as they decide a core.
        for (clamp, row) in [
            (Some(clamp(ClampType::Screw)), 5),
            (Some(clamp(ClampType::Spring)), 5),
            (None, 5),
            (Some(clamp(ClampType::Plug)), 1),
            (Some(clamp(ClampType::RingStud)), 2),
        ] {
            let (r, _) = rule_for(clamp.as_ref(), None, true, &every);
            assert_eq!(r.row, row, "{clamp:?}");
        }
        assert!(
            TREATMENT_RULES
                .iter()
                .all(|r| !r.verified && !r.source.is_empty())
        );
        // The default (the owner's shop rule): a fine-stranded end into a spring or push-in clamp stays bare, into a
        // screw clamp it takes a ferrule.
        let default = FerruleRule::default();
        for (kind, row) in [
            (ClampType::Spring, 6),
            (ClampType::PushIn, 6),
            (ClampType::Screw, 7),
        ] {
            assert_eq!(
                rule_for(Some(&clamp(kind.clone())), Some(5), false, &default)
                    .0
                    .row,
                row,
                "{kind:?}"
            );
        }
    }
}
