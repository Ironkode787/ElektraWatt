// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-FL pack, its 1.0 rules (doc 11 §6, doc 15 §4.5.3): EW-FL-005 … -010, -012, -014, -023, -025 and -026. They read the
//! media propagation, the effective tube properties and the physical tubes of `ew-derive` (doc 11 §5).
//!
//! Texts name a tube by its line tag, else by its two ends (`-201U3-Q1:2 → -203Q1:A`), a port by `DT:port` and a
//! medium by its name; lists are in natural order. IDs enter only targets and fingerprints.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{
    CpRef, FluidNets, FunctionCps, Galleries, JointMisfit, MediumKey, MediumOrigin, MediumZones, NetId,
    PortSize, PotentialFlow, PotentialPartition, Q, TubeLength, TubePlace, TubeRow, TubeRows, cp_label,
    is_fluid, is_fluid_terminal, node_net, parent_chain, solenoid_coil, valve_functions, valve_solenoids,
};
use ew_ids::Id;
use ew_mltext::{Ident, natural_key};
use ew_model::EndpointKey;
use ew_schema::{
    AcDc, ContactKind, CpOverride, Device, FluidPortRole, Function, Kind, LineTagScheme, MountingSurface,
    NumberSpec, Placement, PotentialType, SupplyKind, SurfaceKind,
};
use ew_units::Dec3;

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::term::full_tag;
use crate::rules::{and_listed, device_tag};
use ew_l10n::{Text, TextArg};

/// A tube as the messages name it: its line tag, else its two ends ("tee" at a junction), as the subject prints it and
/// in the reader's language.
fn tube_text(q: &Q, r: &TubeRow) -> (String, TextArg) {
    let name = r.name_arg(q, &ew_derive::short_names(q));
    (name.english(), name)
}

/// Whether a CP of a function carries a closure.
fn closed(q: &Q, f: Id<Function>, idx: u16) -> bool {
    q.functions().get(f).is_some_and(|x| {
        x.cp_overrides
            .iter()
            .any(|o: &CpOverride| o.idx == idx && o.closure.is_some())
    })
}

/// The members of a net, or the node alone for a net of one node.
fn members(q: &Q, net: NetId, alone: EndpointKey) -> Vec<EndpointKey> {
    let nets = q.get::<FluidNets>(());
    nets.net_of(alone).map_or_else(
        || vec![alone],
        |n| {
            debug_assert_eq!(n.id, net);
            n.members.clone()
        },
    )
}

macro_rules! meta {
    ($name:ident, $id:literal, $message:literal, $code:literal, $kind:ident, $modes:literal, $sev:ident, $scope:ident) => {
        #[doc = concat!($id, " (doc 11 §6): 1.0.")]
        pub const $name: RuleMeta = RuleMeta {
            id: $id,
            message: key!($message),
            code: $code,
            kind: RuleKind::$kind,
            modes: Modes::letters($modes),
            severity: Severity::$sev,
            release_severity: None,
            scope: ScopeKind::$scope,
            supersedes: &[],
            release: Release::V1_0,
        };
    };
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-005

meta!(
    TWO_MEDIA,
    "EW-FL-005",
    "rule-ew-fl-005",
    "120005",
    Conflict,
    "or",
    Error,
    Project
);

/// EW-FL-005 (FR-FLU-019): a fluid net that two different media reach directly (two definition points, or a
/// definition and a regulator's outlet); target the net's lines, else its definition points.
#[derive(Clone, Copy, Debug)]
pub struct TwoMedia;

impl Rule for TwoMedia {
    fn meta(&self) -> &'static RuleMeta {
        &TWO_MEDIA
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let zones = q.get::<MediumZones>(());
        let nets = q.get::<FluidNets>(());
        let mut out = Vec::new();
        for (net, keys) in &zones.media {
            let direct: BTreeSet<&MediumKey> = keys
                .iter()
                .filter(|(_, o)| *o == MediumOrigin::Direct)
                .map(|(k, _)| k)
                .collect();
            if direct.len() < 2 {
                continue;
            }
            let found = nets.nets.iter().find(|n| n.id == *net);
            let mut targets: Vec<Target> = found
                .map(|n| {
                    n.connections
                        .iter()
                        .map(|c| Target::new(Kind::Connection, *c))
                        .collect()
                })
                .unwrap_or_default();
            let first = found.and_then(|n| n.members.iter().find_map(|m| CpRef::of(*m)));
            if targets.is_empty() {
                targets = q
                    .table::<ew_schema::MediumDef>()
                    .iter()
                    .filter(|(_, d)| EndpointKey::of(&d.at).and_then(|a| node_net(q, a)) == Some(*net))
                    .map(|(id, _)| Target::new(Kind::MediumDef, id))
                    .collect();
            }
            let at = first
                .map(|cp| cp_label(q, cp))
                .unwrap_or_else(|| "a fluid net".to_owned());
            // The pressure behind a regulator is the finding's, which writes its decimal mark.
            let said = |k: &&MediumKey| match k {
                MediumKey::Regulated(m, p) => {
                    let name = TextArg::Ml(MediumKey::Defined(*m).text(q));
                    TextArg::Text(ew_derive::text::medium_regulated(name, *p))
                }
                k => TextArg::Ml(k.text(q)),
            };
            let mut media: Vec<TextArg> = direct.iter().map(said).collect();
            media.sort_by_cached_key(|m| natural_key(&m.english()));
            out.push(
                Finding::new(&TWO_MEDIA, targets, "media", at.clone())
                    .arg("at", at)
                    .arg("media", and_listed(media)),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-006

meta!(
    TUBE_MISFIT,
    "EW-FL-006",
    "rule-ew-fl-006",
    "120006",
    Conflict,
    "or",
    Warning,
    Project
);

/// EW-FL-006 (FR-FLU-020, FR-FLU-046): per tube, a pressure rating below the highest nominal pressure its net carries;
/// at an end without a fitting an outer diameter other than the push-in size of the port ([`ew_derive::PortEnd`]);
/// at an end with a fitting the fitting's thread, stem or tube size other than the port's thread, push-in size or stem
/// ([`ew_derive::fitting_misfit`]: `thread`, `stem`, `holds`) or its tube size other than the tube's outer diameter
/// (`fitting_od`). A value the port, the fitting or the tube does not name is not compared. One
/// finding per misfit, target the tube. At a tee whose part does not take the tubes that meet there
/// ([`ew_derive::fits_tee`], doc 11 §2.8 rule 24) one finding, target the tee (`tee`).
#[derive(Clone, Copy, Debug)]
pub struct TubeMisfit;

impl Rule for TubeMisfit {
    fn meta(&self) -> &'static RuleMeta {
        &TUBE_MISFIT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        let zones = q.get::<MediumZones>(());
        for r in q.get::<TubeRows>(()).iter() {
            let (text, text_nl) = tube_text(q, r);
            if let (Some(rating), Some(p)) = (
                &r.props.p_rating,
                r.net.and_then(|n| zones.highest_pressure(q, n)),
            ) && rating.value < p
            {
                out.push(
                    Finding::new(
                        &TUBE_MISFIT,
                        [Target::new(Kind::Connection, r.id)],
                        "rating",
                        text.clone(),
                    )
                    .arg("form", "rating")
                    .arg("tube", text_nl.clone())
                    .arg("rating", rating.value.to_string())
                    .arg("pressure", p.to_string()),
                );
            }
            let od = r.props.od.as_ref().map(|o| o.value);
            for end in [&r.from, &r.to] {
                let EndpointKey::Cp(..) = end.at else { continue };
                let misfit = |form: &'static str| {
                    Finding::new(
                        &TUBE_MISFIT,
                        [Target::new(Kind::Connection, r.id)],
                        format!("{form} {}", end.text),
                        text.clone(),
                    )
                    .arg("form", form)
                    .arg("tube", text_nl.clone())
                    .arg("port", end.text.clone())
                };
                // At an end with a fitting the fitting is what the port and the tube must fit.
                if let Some(copy) = end.fitting.and_then(|p| q.parts().get(p).cloned()) {
                    let Some(fitting) = ew_derive::fitting_data(&copy.item) else {
                        continue;
                    };
                    let part = copy.item.part_number.as_str().to_owned();
                    // The sizes alone: a fitting of another kind than its port takes is EW-FL-031's.
                    if let Some(JointMisfit::Size(own, port)) = ew_derive::fitting_misfit(fitting, &end.what)
                    {
                        let form = match own {
                            PortSize::Stem(_) => "stem",
                            PortSize::PushIn(_) => "holds",
                            _ => "thread",
                        };
                        out.push(
                            misfit(form)
                                .arg("part", part.clone())
                                .arg("fitting_thread", own.measure())
                                .arg("port_thread", port.measure()),
                        );
                    }
                    if let (Some(takes), Some(od)) = (fitting.tube_od, od)
                        && takes != od
                    {
                        out.push(
                            misfit("fitting_od")
                                .arg("part", part)
                                .arg("fitting_od", ew_derive::mm_micro(takes))
                                .arg("od", ew_derive::mm_micro(od)),
                        );
                    }
                    continue;
                }
                if let (Some(od), Some(port_od)) = (od, end.what.push_in())
                    && port_od != od
                {
                    out.push(
                        misfit("od")
                            .arg("od", ew_derive::mm_micro(od))
                            .arg("port_od", ew_derive::mm_micro(port_od)),
                    );
                }
            }
        }
        out.extend(tee_misfits(q));
        out
    }
}

/// The findings of EW-FL-006 at the tees: a tee's part that does not take its tubes. A tee with a tube without a size
/// (EW-FL-007's) and a part without fitting data are not judged.
fn tee_misfits(q: &Q) -> Vec<Finding> {
    let rows = q.get::<TubeRows>(());
    let short = ew_derive::short_names(q);
    let found = ew_derive::tube_tees(q).into_iter().filter_map(|tee| {
        let set = q.junctions().get(tee.junction)?.fitting.as_ref()?.copy;
        let copy = q.parts().get(set)?;
        let (fitting, ods) = (ew_derive::fitting_data(&copy.item)?, tee.ods?);
        let mut sorted = ods.clone();
        sorted.sort_unstable();
        if ew_derive::fits_tee(fitting, &sorted) {
            return None;
        }
        let tubes = and_listed(tee.tubes.iter().map(|i| rows[*i].name_arg(q, &short)));
        let sizes = ods
            .into_iter()
            .map(|od| TextArg::Measured(ew_derive::mm_micro(od)));
        let at = Target::new(Kind::Junction, tee.junction);
        Some(
            Finding::new(&TUBE_MISFIT, [at], "tee", tubes.english())
                .arg("form", "tee")
                .arg("tubes", tubes)
                .arg("part", copy.item.part_number.as_str().to_owned())
                .arg("sizes", and_listed(sizes)),
        )
    });
    found.collect()
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-007

meta!(
    NO_TUBE_SPEC,
    "EW-FL-007",
    "rule-ew-fl-007",
    "120007",
    Completeness,
    "or",
    Warning,
    Project
);

/// EW-FL-007 (FR-FLU-020): a tube without an effective outer and inner diameter and material (doc 11 §5.4); target the
/// tube.
#[derive(Clone, Copy, Debug)]
pub struct NoTubeSpec;

impl Rule for NoTubeSpec {
    fn meta(&self) -> &'static RuleMeta {
        &NO_TUBE_SPEC
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        q.get::<TubeRows>(())
            .iter()
            .filter(|r| !r.props.is_specified())
            .map(|r| {
                let (text, text_nl) = tube_text(q, r);
                // A tube the tube table showed as 6×4 had "no tube specification"; it lacked a
                // material, and the finding says so.
                let size = r.props.size_text();
                let missing = if size.is_empty() { "spec" } else { "material" };
                Finding::new(
                    &NO_TUBE_SPEC,
                    [Target::new(Kind::Connection, r.id)],
                    "spec",
                    text.clone(),
                )
                .arg("tube", text_nl)
                .arg("missing", missing)
                .arg("size", size)
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-016

/// EW-FL-016 "Tube without a length" (doc 11 §6): completeness, o r, a missing length a warning and an estimate an
/// info while drawing, each an error at a release; project; the pack's 1.0 content (built in 0.5.0).
pub const NO_TUBE_LENGTH: RuleMeta = RuleMeta {
    id: "EW-FL-016",
    message: key!("rule-ew-fl-016"),
    code: "120016",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-016 (FR-FLU-046, doc 11 §2.4 rule 5): a tube whose length is missing (form `missing`, or `no_location` where
/// an end has no location an estimate could match) or only an estimate (`estimate`); one finding per tube, target the
/// tube. No quick fix: the length is a person's to type.
#[derive(Clone, Copy, Debug)]
pub struct NoTubeLength;

impl Rule for NoTubeLength {
    fn meta(&self) -> &'static RuleMeta {
        &NO_TUBE_LENGTH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for r in q.get::<TubeRows>(()).iter() {
            let (text, text_nl) = tube_text(q, r);
            let finding = |form: &'static str| {
                Finding::new(
                    &NO_TUBE_LENGTH,
                    [Target::new(Kind::Connection, r.id)],
                    "length",
                    text.clone(),
                )
                .arg("form", form)
                .arg("tube", text_nl.clone())
            };
            match r.length {
                TubeLength::Typed(_) => {}
                TubeLength::Estimate { length, .. } => out.push(
                    finding("estimate")
                        .arg(
                            "length",
                            ew_derive::layout::metres_of_nm(length.0.into()).to_string(),
                        )
                        .with_severity(Severity::Info)
                        .at_release(Severity::Error),
                ),
                TubeLength::Missing => {
                    // The end without a location, a device's first: no estimate can match it.
                    let unplaced = [&r.from, &r.to]
                        .into_iter()
                        .find(|e| e.location_node.is_none() && e.device.is_some())
                        .or_else(|| [&r.from, &r.to].into_iter().find(|e| e.location_node.is_none()));
                    out.push(
                        match unplaced {
                            Some(end) => {
                                finding("no_location").arg("end", end.arg(q, &ew_derive::short_names(q)))
                            }
                            None => finding("missing"),
                        }
                        .at_release(Severity::Error),
                    );
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-022

meta!(
    TUBE_NUMBER_CONFLICT,
    "EW-FL-022",
    "rule-ew-fl-022",
    "120022",
    Conflict,
    "or",
    Error,
    Project
);

/// EW-FL-022 (FR-FLU-011, doc 11 §2.4 rule 4): one number on two tubes or more, one finding per number, the tubes named
/// by their ends, target their lines. The quick fix takes the number off every tube but one: under the line-tag scheme
/// `page_counter` each gets the next free number of its page, without one it has none; the one that keeps the number is
/// the first whose own it is (a frozen tag), else the first.
#[derive(Clone, Copy, Debug)]
pub struct TubeNumberConflict;

impl Rule for TubeNumberConflict {
    fn meta(&self) -> &'static RuleMeta {
        &TUBE_NUMBER_CONFLICT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let rows = q.get::<TubeRows>(());
        let mut shown: BTreeMap<&str, Vec<&TubeRow>> = BTreeMap::new();
        for r in rows.iter().filter(|r| !r.tag.is_empty()) {
            shown.entry(&r.tag).or_default().push(r);
        }
        shown
            .into_iter()
            .filter(|(_, tubes)| tubes.len() > 1)
            .map(|(number, tubes)| {
                let short = ew_derive::short_names(q);
                let end = |e: &ew_derive::TubeEnd| e.arg(q, &short);
                let ends = tubes
                    .iter()
                    .map(|r| TextArg::from(ew_derive::text::tube_ends(end(&r.from), end(&r.to))));
                let own = |r: &&TubeRow| {
                    ew_derive::tube_number_line(q, r.id)
                        .is_some_and(|c| matches!(c.number, NumberSpec::Frozen(_)))
                };
                let keeps = tubes.iter().position(own).unwrap_or(0);
                let anew: Vec<String> = tubes
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != keeps)
                    .flat_map(|(_, r)| r.constituents.iter().map(ToString::to_string))
                    .collect();
                let per_page = q.project().settings.fluid.line_tags == Some(LineTagScheme::PageCounter);
                Finding::new(
                    &TUBE_NUMBER_CONFLICT,
                    tubes
                        .iter()
                        .flat_map(|r| &r.constituents)
                        .map(|l| Target::new(Kind::Connection, *l)),
                    "",
                    number.to_owned(),
                )
                .arg("tubes", and_listed(ends))
                .arg("count", tubes.len().to_string())
                .arg("number", number.to_owned())
                .with_fix(QuickFix {
                    label: if per_page {
                        text!("fix-number-tubes-anew")
                    } else {
                        text!("fix-take-tube-number-off")
                    },
                    command: "fields.set".to_owned(),
                    params: serde_json::json!({
                        "kind": "connection", "targets": anew, "path": "number", "value": null
                    }),
                })
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-008

meta!(
    EXHAUST_OPEN,
    "EW-FL-008",
    "rule-ew-fl-008",
    "120008",
    Completeness,
    "o",
    Info,
    Project
);

/// Whether a role is an exhaust role (3, 5, 82, 84).
fn exhaust_role(role: &Option<FluidPortRole>) -> bool {
    matches!(
        role,
        Some(
            FluidPortRole::Exhaust3
                | FluidPortRole::Exhaust5
                | FluidPortRole::PilotExhaust82
                | FluidPortRole::PilotExhaust84
        )
    )
}

/// EW-FL-008 (FR-FLU-021): a fluid net whose ports all have exhaust roles, or that carries exhaust, with no line (a
/// collector), no closure (a silencer, plug or blanking) and no port of another role; one finding per net, target
/// the functions of its ports. A gallery of a valve terminal is named as the terminal's gallery. Off by default
/// (`pre-delivery` and `migration` switch it off).
#[derive(Clone, Copy, Debug)]
pub struct ExhaustOpen;

impl Rule for ExhaustOpen {
    fn meta(&self) -> &'static RuleMeta {
        &EXHAUST_OPEN
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let fitted = |f: Id<Function>| {
            (q.functions().get(f).and_then(|x| x.device)).is_none_or(|d| ew_derive::is_fitted(q, d))
        };
        // Every exhaust port, by its net.
        let mut by_net: BTreeMap<NetId, EndpointKey> = BTreeMap::new();
        let mut functions: Vec<Id<Function>> = q.functions().ids().filter(|f| fitted(*f)).collect();
        functions.sort();
        for f in functions {
            for cp in q.get::<FunctionCps>(f).iter() {
                if exhaust_role(&cp.port_role) {
                    let at = EndpointKey::Cp(f, cp.idx);
                    if let Some(net) = node_net(q, at) {
                        by_net.entry(net).or_insert(at);
                    }
                }
            }
        }
        // The gallery segments by the net of their first member: (terminal, gallery).
        let mut galleries: BTreeMap<NetId, (Id<Device>, FluidPortRole)> = BTreeMap::new();
        for vt in q.devices().ids().filter(|d| is_fluid_terminal(q, *d)) {
            for s in q.get::<Galleries>(vt).iter() {
                if let Some(net) = s.members.first().and_then(|m| node_net(q, *m)) {
                    galleries.insert(net, (vt, s.gallery.clone()));
                }
            }
        }
        let nets = q.get::<FluidNets>(());
        let zones = q.get::<MediumZones>(());
        let mut out = Vec::new();
        for (net, alone) in by_net {
            if nets.net_of(alone).is_some_and(|n| !n.connections.is_empty()) {
                continue; // a collector line
            }
            let ports = members(q, net, alone);
            let mut all_exhaust = true;
            let mut texts = Vec::new();
            let mut targets = Vec::new();
            let mut any_closed = false;
            for m in &ports {
                let EndpointKey::Cp(f, idx) = *m else { continue };
                if !fitted(f) {
                    continue;
                }
                let role = q
                    .get::<FunctionCps>(f)
                    .iter()
                    .find(|c| c.idx == idx)
                    .and_then(|c| c.port_role.clone());
                all_exhaust &= exhaust_role(&role);
                any_closed |= closed(q, f, idx);
                texts.push(cp_label(q, CpRef::new(f, idx)));
                targets.push(Target::new(Kind::Function, f));
            }
            let carries = zones.keys(net).any(|(k, _)| k.is_exhaust());
            if any_closed || !(all_exhaust || carries) {
                continue;
            }
            texts.sort_by_key(|s| natural_key(s));
            let finding = match galleries.get(&net) {
                Some((vt, g)) => {
                    let (vt_text, g) = (device_tag(q, *vt), gallery_number(g));
                    Finding::new(
                        &EXHAUST_OPEN,
                        targets,
                        format!("gallery {g}"),
                        full_tag(q, *vt, ew_derive::text::record_name(ew_schema::Kind::Device)),
                    )
                    .arg("form", "gallery")
                    .arg("terminal", vt_text)
                    .arg("gallery", g)
                    .arg("count", texts.len().to_string())
                }
                None => Finding::new(&EXHAUST_OPEN, targets, "ports", texts[0].clone())
                    .arg("form", "ports")
                    .arg("ports", and_listed(texts.iter().cloned())),
            };
            out.push(finding);
        }
        out
    }
}

/// The port number of a gallery ("1", "3", "5", "82", "84").
fn gallery_number(g: &FluidPortRole) -> &'static str {
    match g {
        FluidPortRole::Supply1 => "1",
        FluidPortRole::Exhaust3 => "3",
        FluidPortRole::Exhaust5 => "5",
        FluidPortRole::PilotExhaust82 => "82",
        FluidPortRole::PilotExhaust84 => "84",
        _ => "?",
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-009

meta!(
    COIL_VOLTAGE,
    "EW-FL-009",
    "rule-ew-fl-009",
    "120009",
    Conflict,
    "or",
    Error,
    Device
);

/// A voltage as the messages print it: "24 V", "24 V DC".
pub(crate) fn volts(v: Dec3, env: Option<&AcDc>) -> String {
    match env {
        Some(AcDc::Ac) => format!("{v} V AC"),
        Some(AcDc::Dc) => format!("{v} V DC"),
        _ => format!("{v} V"),
    }
}

/// A pin of a coil or of the module that switches it, and the potential there as the flow brings it (doc 08 §14.6): a
/// coil behind a contact or a breaker is fed with what comes in upstream.
struct Feed {
    at: CpRef,
    ptype: Option<PotentialType>,
    voltage: Option<Dec3>,
    env: Option<AcDc>,
}

impl Feed {
    fn is_phase(&self) -> bool {
        matches!(
            self.ptype,
            Some(PotentialType::L1 | PotentialType::L2 | PotentialType::L3)
        )
    }
}

/// The potentials at `cps` as the flow brings them.
fn feeds_at(q: &Q, cps: impl IntoIterator<Item = CpRef>) -> Vec<Feed> {
    let partition = q.get::<PotentialPartition>(());
    cps.into_iter()
        .filter_map(|at| {
            let p = partition.potential_at(at.key())?;
            let flow = q.get::<PotentialFlow>(p.id);
            let flow = flow.as_ref().as_ref()?;
            Some(Feed {
                at,
                ptype: flow.ptype.as_ref().map(|a| a.value.clone()),
                voltage: flow.voltage.as_ref().map(|a| a.value),
                env: flow.env.as_ref().and_then(|a| a.value.ac_dc.clone()),
            })
        })
        .collect()
}

/// The feeding pins of one coil, or of the module that switches it, that do not fit the coil's voltage (doc 08 §14.6
/// rules 3 to 6): a return is never compared, whatever voltage it states; the voltage of a phase is by convention the
/// one between the phases, so a coil from a phase to a return fits it or it over √3 and a coil between two phases it or
/// it times √3, since people type either; every other feed must state the coil's voltage. AC against DC is a mismatch
/// only where the coil and the potential both name one.
fn misfits(q: &Q, pins: &[Feed], voltage: Dec3, env: Option<&AcDc>) -> Vec<String> {
    let known = |e: Option<&AcDc>| matches!(e, Some(AcDc::Ac | AcDc::Dc));
    let between = pins
        .iter()
        .filter(|p| p.is_phase())
        .map(|p| format!("{:?}", p.ptype))
        .collect::<BTreeSet<_>>()
        .len()
        > 1;
    pins.iter()
        .filter(|p| !p.ptype.as_ref().is_some_and(ew_derive::is_return))
        .filter_map(|p| {
            let v = p.voltage?;
            let fits = if p.is_phase() {
                ew_derive::is_near(voltage, v, 0)
                    || ew_derive::is_near(voltage, v, if between { 1 } else { -1 })
            } else {
                v == voltage
            };
            let current = known(p.env.as_ref()) && known(env) && p.env.as_ref() != env;
            (!fits || current).then(|| format!("{} ({})", cp_label(q, p.at), volts(v, p.env.as_ref())))
        })
        .collect()
}

/// The pins that feed solenoid `solenoid` of the valve `valve` inside its valve terminal (doc 11 §3.2, "What feeds a
/// solenoid"): on a multipin the plug pin it is wired through ([`ew_derive::solenoid_pin`]); with a bus node the L+ of a
/// `load` supply group, of the bound channel's module or the first device above it, and where none is named the pins of
/// the terminal that carry L+.
fn solenoid_feed(q: &Q, valve: Id<Device>, solenoid: &Ident) -> Vec<CpRef> {
    if let Some((terminal, pin)) = ew_derive::solenoid_pin(q, valve, solenoid.as_str()) {
        return pins_of(q, terminal, |c| c.designation == pin);
    }
    let Some(coil) = solenoid_coil(q, valve, solenoid) else {
        return Vec::new();
    };
    let parts = q.parts();
    let channels = q.table::<ew_schema::Channel>();
    let bound = q.get::<ew_derive::ChannelsByCp>(());
    for ch in bound.at_cp(coil.function, coil.idx) {
        let Some(module) = channels.get(ch).map(|c| c.module) else {
            continue;
        };
        let above = parent_chain(q, module);
        for d in &above {
            let Some(dev) = q.devices().get(*d) else { continue };
            let load: Vec<String> = (dev.parts.iter())
                .filter_map(|u| parts.get(u.part.copy)?.item.sections.plc.clone())
                .flat_map(|plc| plc.supply_groups)
                .filter(|g| g.kind == SupplyKind::Load)
                .map(|g| g.cps.l_plus.as_str().to_owned())
                .collect();
            if !load.is_empty() {
                return pins_of(q, *d, |c| load.contains(&c.designation));
            }
        }
        if let Some(terminal) = above.into_iter().find(|d| is_fluid_terminal(q, *d)) {
            return pins_of(q, terminal, |c| c.potential_role == Some(PotentialType::LPlus));
        }
    }
    Vec::new()
}

/// The connection points of `device` that `is` holds for, its functions in the order of their IDs.
fn pins_of(q: &Q, device: Id<Device>, is: impl Fn(&ew_derive::Cp) -> bool) -> Vec<CpRef> {
    let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    functions.sort();
    let mut out = Vec::new();
    for f in functions {
        let cps = q.get::<FunctionCps>(f);
        out.extend(cps.iter().filter(|c| is(c)).map(|c| CpRef::new(f, c.idx)));
    }
    out
}

/// EW-FL-009 (FR-FLU-019): a device whose part's coil voltage does not fit the potential that feeds the coil
/// ([`misfits`]): at a physical coil, the potentials at its CPs; at a valve's coil inside a valve terminal, the
/// potentials at the pins that feed it ([`solenoid_feed`]), of which one that fits is enough, since the program does not
/// know which of several feeds the valves. One finding per device listing the feeding points; target the device.
#[derive(Clone, Copy, Debug)]
pub struct CoilVoltage;

impl Rule for CoilVoltage {
    fn meta(&self) -> &'static RuleMeta {
        &COIL_VOLTAGE
    }

    /// A coil fed by potentials without a voltage is compared with none.
    fn needs(&self) -> &'static [crate::rule::Need] {
        &[crate::rule::Need::Voltage]
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let Some(dev) = (q.devices().get(d)).filter(|_| ew_derive::is_fitted(q, d)) else {
            return Vec::new();
        };
        let parts = q.parts();
        let Some((voltage, env, solenoids)) = dev.parts.iter().find_map(|u| {
            let item = &parts.get(u.part.copy)?.item;
            let coil = item.sections.fluid.as_ref().and_then(|f| f.coil.as_ref());
            Some((
                ew_derive::coil_voltage(item)?,
                coil.and_then(|c| c.env.clone()),
                valve_solenoids(item).map(<[_]>::to_vec).unwrap_or_default(),
            ))
        }) else {
            return Vec::new();
        };
        let mut wrong: BTreeSet<String> = BTreeSet::new();
        let functions = q.functions();
        let fndefs = q.fndefs();
        let mut own: Vec<Id<Function>> = q.idx().functions_of_device(d).collect();
        own.sort();
        for f in own {
            let coil = functions
                .get(f)
                .and_then(|x| fndefs.get(x.def))
                .is_some_and(|x| x.item.contact_kind == ContactKind::Coil);
            if !coil {
                continue;
            }
            let physical: Vec<CpRef> = q
                .get::<FunctionCps>(f)
                .iter()
                .filter(|c| c.physical && !is_fluid(&c.discipline))
                .map(|c| CpRef::new(f, c.idx))
                .collect();
            wrong.extend(misfits(q, &feeds_at(q, physical), voltage, env.as_ref()));
        }
        for s in &solenoids {
            let found: Vec<Vec<String>> = (feeds_at(q, solenoid_feed(q, d, s)).iter())
                .map(|pin| misfits(q, std::slice::from_ref(pin), voltage, env.as_ref()))
                .collect();
            if found.iter().all(|m| !m.is_empty()) {
                wrong.extend(found.into_iter().flatten());
            }
        }
        let mut wrong: Vec<String> = wrong.into_iter().collect();
        if wrong.is_empty() {
            return Vec::new();
        }
        wrong.sort_by_key(|s| natural_key(s));
        let takes = volts(voltage, env.as_ref());
        vec![
            Finding::new(
                &COIL_VOLTAGE,
                [Target::new(Kind::Device, d)],
                "voltage",
                full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
            )
            .arg("device", device_tag(q, d))
            .arg("voltage", takes)
            .arg("count", super::system::one_or_many(wrong.len()))
            .arg("feeds", and_listed(wrong)),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-010

meta!(
    NO_SUPPLY,
    "EW-FL-010",
    "rule-ew-fl-010",
    "120010",
    Completeness,
    "or",
    Warning,
    Device
);

/// Whether a net carries a medium (not exhaust) or reaches a node outside the devices of `inside`: a junction, or a
/// CP of another device.
fn supplied(q: &Q, net: NetId, alone: EndpointKey, inside: &dyn Fn(Id<Device>) -> bool) -> bool {
    if q.get::<MediumZones>(()).keys(net).any(|(k, _)| !k.is_exhaust()) {
        return true;
    }
    members(q, net, alone).iter().any(|m| match m {
        EndpointKey::Junction(_) => true,
        EndpointKey::Cp(f, _) => q
            .functions()
            .get(*f)
            .and_then(|x| x.device)
            .is_none_or(|d| !inside(d)),
    })
}

/// EW-FL-010 (FR-FLU-020): a valve terminal whose gallery-1 segment, or a valve outside a terminal whose port 1,
/// carries no medium and reaches no member outside the terminal (outside the valve); target the terminal or the
/// valve. A terminal or a valve that is not fitted is skipped.
#[derive(Clone, Copy, Debug)]
pub struct NoSupply;

impl Rule for NoSupply {
    fn meta(&self) -> &'static RuleMeta {
        &NO_SUPPLY
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if !ew_derive::is_fitted(q, d) {
            return out;
        }
        if is_fluid_terminal(q, d) {
            let inside = |x: Id<Device>| parent_chain(q, x).contains(&d);
            for s in q
                .get::<Galleries>(d)
                .iter()
                .filter(|s| s.gallery == FluidPortRole::Supply1)
            {
                let Some(first) = s.members.first() else { continue };
                let Some(net) = node_net(q, *first) else { continue };
                if supplied(q, net, *first, &inside) {
                    continue;
                }
                let vt = device_tag(q, d);
                out.push(
                    Finding::new(
                        &NO_SUPPLY,
                        [Target::new(Kind::Device, d)],
                        format!("gallery {}", cp_text(q, *first)),
                        full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                    )
                    .arg("form", "gallery")
                    .arg("device", vt),
                );
            }
            return out;
        }
        if parent_chain(q, d).iter().any(|a| is_fluid_terminal(q, *a)) {
            return out;
        }
        let inside = |x: Id<Device>| x == d;
        for f in valve_functions(q, d) {
            for cp in q.get::<FunctionCps>(f).iter() {
                if cp.port_role != Some(FluidPortRole::Supply1) {
                    continue;
                }
                let at = EndpointKey::Cp(f, cp.idx);
                let Some(net) = node_net(q, at) else { continue };
                if supplied(q, net, at, &inside) {
                    continue;
                }
                let valve = device_tag(q, d);
                out.push(
                    Finding::new(
                        &NO_SUPPLY,
                        [Target::new(Kind::Function, f)],
                        format!("port {}", cp.designation),
                        full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                    )
                    .arg("form", "valve")
                    .arg("device", valve)
                    .arg("port", cp.designation.clone()),
                );
            }
        }
        out
    }
}

/// A node as a fingerprint discriminator names it.
fn cp_text(q: &Q, at: EndpointKey) -> String {
    CpRef::of(at).map(|cp| cp_label(q, cp)).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-012

meta!(
    PORT_ROLE_CONFLICT,
    "EW-FL-012",
    "rule-ew-fl-012",
    "120012",
    Conflict,
    "or",
    Warning,
    Project
);

/// EW-FL-012 (FR-FLU-032): in one fluid net, two ports of one valve function that are not all exhausts (two exhausts
/// of one valve may share a silencer); or a working port of a valve joined to an exhaust port of another device's
/// valve, or to a supply plate's exhaust tap (it is the valves' exhaust gallery), with no valve between them. A working
/// port into an inlet (port 1 of another valve, of a manifold, of a quick-exhaust, shuttle or service unit) is how a
/// circuit is built, and the ports of another component that is no valve (a silencer, a regulator's exhaust) never
/// conflict. Target the net's lines.
#[derive(Clone, Copy, Debug)]
pub struct PortRoleConflict;

impl Rule for PortRoleConflict {
    fn meta(&self) -> &'static RuleMeta {
        &PORT_ROLE_CONFLICT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let functions = q.functions();
        let fndefs = q.fndefs();
        let mut out = Vec::new();
        for net in q.get::<FluidNets>(()).nets.iter() {
            if net.connections.is_empty() {
                continue; // a gallery alone joins ports by design
            }
            let targets: Vec<Target> = net
                .connections
                .iter()
                .map(|c| Target::new(Kind::Connection, *c))
                .collect();
            // Per valve function: its ports in the net, and whether every one is an exhaust.
            let mut by_valve: BTreeMap<Id<Function>, (Vec<String>, bool)> = BTreeMap::new();
            let mut working: Vec<(Option<Id<Device>>, String)> = Vec::new();
            let mut exhausts: Vec<(Option<Id<Device>>, String)> = Vec::new();
            for m in &net.members {
                let EndpointKey::Cp(f, idx) = *m else { continue };
                let Some(def) = functions.get(f).and_then(|x| fndefs.get(x.def)) else {
                    continue;
                };
                let Some(cp) = q.get::<FunctionCps>(f).iter().find(|c| c.idx == idx).cloned() else {
                    continue;
                };
                // A valve's ports, and a supply plate's taps, which are on the valves' sides.
                let side = ew_derive::ValvePort::of(&def.item, cp.port_role.as_ref());
                let valve = def.item.contact_kind == ContactKind::Valve;
                if !valve && side.is_none() {
                    continue;
                }
                let text = cp_label(q, CpRef::new(f, idx));
                let device = functions.get(f).and_then(|x| x.device);
                if valve {
                    let exhaust = exhaust_role(&cp.port_role);
                    let entry = by_valve.entry(f).or_insert((Vec::new(), true));
                    entry.0.push(text.clone());
                    entry.1 &= exhaust;
                }
                match side {
                    Some(ew_derive::ValvePort::Working) => working.push((device, text)),
                    Some(ew_derive::ValvePort::Exhaust) => exhausts.push((device, text)),
                    None => {}
                }
            }
            for (ports, _) in by_valve
                .values()
                .filter(|(p, all_exhaust)| p.len() > 1 && !all_exhaust)
            {
                let mut ports = ports.clone();
                ports.sort_by_key(|s| natural_key(s));
                out.push(
                    Finding::new(
                        &PORT_ROLE_CONFLICT,
                        targets.clone(),
                        format!("valve {}", ports[0]),
                        ports[0].clone(),
                    )
                    .arg("form", "valve")
                    .arg("ports", and_listed(ports.iter().cloned())),
                );
            }
            for (wd, w) in &working {
                for (fd, f) in &exhausts {
                    if wd == fd {
                        continue;
                    }
                    out.push(
                        Finding::new(
                            &PORT_ROLE_CONFLICT,
                            targets.clone(),
                            format!("role {w} {f}"),
                            w.clone(),
                        )
                        .arg("form", "role")
                        .arg("working", w.clone())
                        .arg("other", f.clone()),
                    );
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-014

meta!(
    LOCATION_CROSSING,
    "EW-FL-014",
    "rule-ew-fl-014",
    "120014",
    Completeness,
    "o",
    Info,
    Project
);

/// EW-FL-014 (FR-FLU-032): a tube whose two ends lie in different locations, or one in a cabinet and one on the machine
/// under the same location ([`ew_derive::TubeRow::location_change`]), with no transition device between them
/// (a bulkhead device, in the wall between the two, ends the tube: a tube with an end at one crosses through it); target
/// the tube. Off by default (`pre-delivery` and `migration` switch it off).
#[derive(Clone, Copy, Debug)]
pub struct LocationCrossing;

impl Rule for LocationCrossing {
    fn meta(&self) -> &'static RuleMeta {
        &LOCATION_CROSSING
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        q.get::<TubeRows>(())
            .iter()
            .filter(|r| !in_a_wall(q, r.from.at) && !in_a_wall(q, r.to.at))
            .filter_map(|r| Some((r, r.location_change(q)?)))
            .map(|(r, places)| {
                let (text, text_nl) = tube_text(q, r);
                let [from, to] = places.map(|p| match p {
                    TubePlace::In(location) => TextArg::from(location),
                    TubePlace::OnMachine => ew_derive::text!("place-the-machine").into(),
                });
                Finding::new(
                    &LOCATION_CROSSING,
                    [Target::new(Kind::Connection, r.id)],
                    "location",
                    text.clone(),
                )
                .arg("tube", text_nl)
                .arg("from", from)
                .arg("to", to)
            })
            .collect()
    }
}

/// Whether `end` is a port of a bulkhead in a wall: an in-line fitting ([`ew_derive::is_fitting`], whoever made its part)
/// whose device is placed on a wall of its cabinet (a door, a side, the top or the bottom), so the tube ending there
/// crosses its location's boundary through it. A fitting on the plate or placed nowhere is in no wall.
fn in_a_wall(q: &Q, end: EndpointKey) -> bool {
    let EndpointKey::Cp(f, _) = end else {
        return false;
    };
    let Some(function) = q.functions().get(f) else {
        return false;
    };
    let fitting = q
        .fndefs()
        .get(function.def)
        .is_some_and(|d| ew_derive::is_fitting(&d.item));
    let surfaces = q.table::<MountingSurface>();
    let placements = q.table::<Placement>();
    fitting
        && function.device.is_some_and(|d| {
            q.idx().placements_of_device(d).any(|p| {
                placements
                    .get(p)
                    .and_then(|pl| super::layout::placement_surface(q, pl))
                    .and_then(|s| surfaces.get(s))
                    .is_some_and(|s| s.kind != SurfaceKind::Plate)
            })
        })
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-023

meta!(
    SUPPLY_NO_MEDIUM,
    "EW-FL-023",
    "rule-ew-fl-023",
    "120023",
    Completeness,
    "or",
    Warning,
    Device
);

/// EW-FL-023 (doc 11 §6): a drawn air supply (a function of the category `Source`) whose port carries no medium. What
/// is behind it has no pressure, so no force, air or tube rating is judged there, and EW-FL-010 is silent: the valves'
/// supply is drawn. One finding per supply, target the supply; no quick fix, since the medium is the person's choice.
#[derive(Clone, Copy, Debug)]
pub struct SupplyWithoutMedium;

impl Rule for SupplyWithoutMedium {
    fn meta(&self) -> &'static RuleMeta {
        &SUPPLY_NO_MEDIUM
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let (functions, fndefs) = (q.functions(), q.fndefs());
        let zones = q.get::<MediumZones>(());
        let dry = |f: Id<Function>| {
            let source = (functions.get(f).and_then(|x| fndefs.get(x.def)))
                .is_some_and(|def| def.item.category.1.as_str() == "Source");
            source
                && q.idx().reps_of_function(f).next().is_some()
                && (q.get::<FunctionCps>(f).iter())
                    .filter(|c| is_fluid(&c.discipline))
                    .filter_map(|c| node_net(q, EndpointKey::Cp(f, c.idx)))
                    .all(|net| zones.keys(net).next().is_none())
        };
        if !q.idx().functions_of_device(d).any(dry) {
            return Vec::new();
        }
        let name = full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device));
        vec![
            Finding::new(&SUPPLY_NO_MEDIUM, [Target::new(Kind::Device, d)], "", name)
                .arg("device", device_tag(q, d)),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-025

meta!(
    REGULATOR_UNSET,
    "EW-FL-025",
    "rule-ew-fl-025",
    "120025",
    Completeness,
    "or",
    Warning,
    Device
);

/// EW-FL-025 (doc 11 §6): a pressure regulator or a service unit that a pressure reaches and that has no set pressure,
/// neither its own nor its part's, nor a medium defined at its outlet: what is behind it is counted at the pressure in
/// front of it. One finding per device, target the device; no quick fix, since the pressure is the person's choice.
#[derive(Clone, Copy, Debug)]
pub struct RegulatorUnset;

impl Rule for RegulatorUnset {
    fn meta(&self) -> &'static RuleMeta {
        &REGULATOR_UNSET
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let Some((_, pressure)) = ew_derive::unset_regulator(q, d) else {
            return Vec::new();
        };
        let name = full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device));
        vec![
            Finding::new(&REGULATOR_UNSET, [Target::new(Kind::Device, d)], "", name)
                .arg("device", device_tag(q, d))
                .arg("pressure", pressure.to_string()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-026

meta!(
    REGULATOR_IDLE,
    "EW-FL-026",
    "rule-ew-fl-026",
    "120026",
    Conflict,
    "or",
    Warning,
    Device
);

/// EW-FL-026 (doc 11 §6): a pressure regulator or a service unit whose set pressure changes nothing: the pressure at its
/// inlet is lower, or a medium defined at its outlet with another pressure counts there. One finding per device, target
/// the device; no quick fix, since which of the two pressures is right is the person's to say.
#[derive(Clone, Copy, Debug)]
pub struct RegulatorIdle;

impl Rule for RegulatorIdle {
    fn meta(&self) -> &'static RuleMeta {
        &REGULATOR_IDLE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let Some((set, by)) = ew_derive::idle_regulator(q, d) else {
            return Vec::new();
        };
        let name = full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device));
        let finding = Finding::new(&REGULATOR_IDLE, [Target::new(Kind::Device, d)], "", name)
            .arg("device", device_tag(q, d))
            .arg("set", set.to_string());
        let media = q.table::<ew_schema::Medium>();
        vec![match by {
            ew_derive::Overruled::Inlet(p) => finding.arg("form", "inlet").arg("pressure", p.to_string()),
            ew_derive::Overruled::Medium(m) => finding.arg("form", "medium").arg(
                "medium",
                media
                    .get(m)
                    .map_or_else(|| Text::bare(""), |m| ew_derive::medium_words(q, m)),
            ),
        }]
    }
}
