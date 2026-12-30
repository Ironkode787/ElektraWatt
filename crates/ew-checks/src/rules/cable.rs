// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-CORE cable rules of the 03x block (doc 15 §4.2; content in doc 08 §8.1): EW-CORE-031,
//! -032, -034, -036, -037 and -038, EW-CORE-033 being in [`core`](super::core); and EW-POT-024, a cable's cores against
//! their protection.
//!
//! # Determinism
//!
//! Texts name cables, cores, wires and external locations by their printed text; lists inside a message are in
//! natural order of that text. IDs enter only targets and fingerprints.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{
    CpRef, DeviceTag, DrawnPageOrder, EndKind, FunctionCps, IpInfoOf, Member, PageRef, PhysicalWire,
    PhysicalWiresOf, PotentialPartition, Q, SettingsMember, WireNumbers, WirePropsOf, company_codes,
    csa_short_of, csa_with_unit, potential_id_at, required_rating,
};
use ew_ids::Id;
use ew_mltext::natural_cmp;
use ew_model::EndpointKey;
use ew_schema::{
    CableCore, ColourCode, Conductor, Connection, ConnectionKind, Csa, Device, ExternalRef, Function,
    FunctionKind, Kind, LibCopy, Page, Part, PotentialType, StructureNode,
};
use ew_units::Dec3;

use crate::engine::touched_ids;
use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
use crate::rules::pot::{final_type, wire_text};
use crate::rules::term::location_text;
use crate::rules::{Named, and_listed, device_tag, listed, wire_ends};
use ew_l10n::{List, TextArg};

// ---------------------------------------------------------------------------------------------------------
// Shared texts

/// A cable as messages print it: its displayed tag without structure (`-106W1`), else `cable`.
pub(crate) fn cable_text(q: &Q, cable: Id<Device>) -> Named {
    q.get::<DeviceTag>(cable)
        .as_ref()
        .as_ref()
        .map_or_else(|| text!("word-cable").into(), |t| t.short().into())
}

/// The conductors of a cable in printed order (core text in natural order, then bytes, then the ID).
fn conductors_of(q: &Q, cable: Id<Device>) -> Vec<(Id<Conductor>, Conductor)> {
    let conductors = q.conductors();
    let mut out: Vec<(Id<Conductor>, Conductor)> = q
        .idx()
        .conductors_of_cable(cable)
        .filter_map(|id| conductors.get(id).map(|c| (id, Conductor::clone(c))))
        .collect();
    out.sort_by(|(ia, a), (ib, b)| {
        natural_cmp(a.core.as_str(), b.core.as_str())
            .then_with(|| a.core.as_str().cmp(b.core.as_str()))
            .then_with(|| ia.cmp(ib))
    });
    out
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-031

/// EW-CORE-031 "Invalid core colour" (doc 15 §4.2): conflict, p o r, error, cable.
pub const INVALID_CORE_COLOUR: RuleMeta = RuleMeta {
    id: "EW-CORE-031",
    message: key!("rule-ew-core-031"),
    code: "003031",
    kind: RuleKind::Conflict,
    modes: Modes::letters("por"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// The codes of a conductor's colour that are neither IEC 60757 codes nor company codes the project's colour
/// profile declares (`declared`), as written, in the specification's order; empty for a valid colour, no colour, or
/// a code of a newer format (not judged).
fn invalid_codes(c: &Conductor, declared: &BTreeSet<String>) -> Vec<String> {
    let Some(colour) = &c.colour else {
        return Vec::new();
    };
    colour
        .codes()
        .iter()
        .filter(|code| match code {
            ColourCode::Iec(_) | ColourCode::Unknown(_) => false,
            ColourCode::Company(x) => !declared.contains(x.as_str()),
            ColourCode::Foreign(_) => true,
        })
        .map(ew_derive::colour_code_text)
        .collect()
}

/// The company codes the project's colour profile declares.
fn declared_codes(q: &Q) -> BTreeSet<String> {
    q.get::<SettingsMember>(Member::ColourProfile)
        .as_ref()
        .as_ref()
        .map(|v| company_codes(v).into_iter().map(|(code, _)| code).collect())
        .unwrap_or_default()
}

/// The EW-CORE-031 finding of conductor `id`, or `None` for a valid colour.
fn colour_finding(q: &Q, id: Id<Conductor>, c: &Conductor, declared: &BTreeSet<String>) -> Option<Finding> {
    let bad = invalid_codes(c, declared);
    if bad.is_empty() {
        return None;
    }
    let core = ew_derive::core_name(c, &ew_derive::short_names(q));
    let shown = c.colour.as_ref().map(ew_derive::colour_text).unwrap_or_default();
    let codes = bad
        .iter()
        .map(|b| format!("\"{b}\""))
        .collect::<Vec<_>>()
        .join(", ");
    Some(
        Finding::new(
            &INVALID_CORE_COLOUR,
            [Target::new(Kind::Conductor, id)],
            "colour",
            core.clone(),
        )
        .arg("core", core)
        .arg("colour", shown)
        .arg("codes", codes),
    )
}

/// EW-CORE-031: a cable core whose colour holds a code that is neither an IEC 60757 code nor a company code the
/// project's colour profile declares (FR-CHK-032, D-17). A foreign code (`{"foreign": "BR"}`), which only a
/// lenient import stores, and an undeclared company code are reported; a code of a newer format is not judged.
/// One finding per conductor: target the conductor, discriminator `colour`. Prevent mode refuses a batch that gives
/// a touched conductor such a colour; a conductor that already held it is reported by the online and
/// release runs, not refused, so a lenient import's project stays editable.
///
/// The "use BN" quick fix of the import finding EW-IMP-008 is not carried here: its alias table
/// (`ew_import_tables::COLOUR_ALIASES`) is outside this crate's allowed dependencies (report).
#[derive(Clone, Copy, Debug)]
pub struct InvalidCoreColour;

impl Rule for InvalidCoreColour {
    fn meta(&self) -> &'static RuleMeta {
        &INVALID_CORE_COLOUR
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        let declared = declared_codes(q);
        conductors_of(q, cable)
            .iter()
            .filter_map(|(id, c)| colour_finding(q, *id, c, &declared))
            .collect()
    }

    fn prevent(&self, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
        let declared = declared_codes(after);
        let declared_before = declared_codes(before);
        let mut out = Vec::new();
        for id in touched_ids::<Conductor>(touched, Kind::Conductor) {
            let Some(c) = after.conductors().get(id).map(|c| Conductor::clone(c)) else {
                continue;
            };
            let Some(finding) = colour_finding(after, id, &c, &declared) else {
                continue;
            };
            let held = before
                .conductors()
                .get(id)
                .is_some_and(|b| b.colour == c.colour && !invalid_codes(b, &declared_before).is_empty());
            if !held {
                out.push(finding);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-032

/// EW-CORE-032 "Core differs from the part" (doc 15 §4.2): conflict, o r, warning, cable.
pub const CORE_DIFFERS_FROM_PART: RuleMeta = RuleMeta {
    id: "EW-CORE-032",
    message: key!("rule-ew-core-032"),
    code: "003032",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// The cable part of a cable device: its own part (`Device::own_part`, the one its cores follow) as its use prints it,
/// where that defines cable cores; an added part never does.
fn cable_part(q: &Q, cable: Id<Device>) -> Option<(Id<Part>, std::sync::Arc<LibCopy<Part>>)> {
    let u = q.devices().get(cable)?.own_part()?;
    ew_derive::printed_part(q, &u.part)
        .filter(|p| !p.item.sections.cable_cores.is_empty())
        .map(|p| (u.part.copy, p))
}

/// The members in which a conductor differs from its core definition, as the arguments of the rule's pattern: per member
/// (`colour`, `csa`, `kind`, `pair`) `yes`, the two values (an unset value as the word `none`), and the separator
/// before it; empty when they agree. A colour or pair the conductor leaves unset (unknown) is not compared.
fn core_differences(c: &Conductor, def: &CableCore) -> Vec<(&'static str, TextArg)> {
    let mut args: Vec<(&'static str, TextArg)> = Vec::new();
    let none = || TextArg::from(text!("word-none"));
    let mut add = |names: [&'static str; 4], ours: TextArg, part: TextArg| {
        let [member, sep, a, b] = names;
        args.push((sep, if args.is_empty() { "" } else { ", " }.into()));
        args.push((member, "yes".into()));
        args.push((a, ours));
        args.push((b, part));
    };
    if let Some(colour) = &c.colour
        && def.colour.as_ref() != Some(colour)
    {
        let part = def
            .colour
            .as_ref()
            .map_or_else(none, |p| ew_derive::colour_text(p).into());
        add(
            ["colour", "sep_colour", "colour_core", "colour_part"],
            ew_derive::colour_text(colour).into(),
            part,
        );
    }
    if c.csa != def.csa {
        let text = |x: &ew_schema::Csa| TextArg::from(csa_with_unit(x).unwrap_or_else(|| "?".to_owned()));
        let [ours, part] = [&c.csa, &def.csa].map(|x| x.as_ref().map_or_else(none, text));
        add(["csa", "sep_csa", "csa_core", "csa_part"], ours, part);
    }
    if c.shield != def.shield {
        let word = |s: bool| if s { "shield" } else { "core" };
        add(
            ["kind", "sep_kind", "kind_core", "kind_part"],
            word(c.shield).into(),
            word(def.shield).into(),
        );
    }
    if let Some(pair) = c.pair
        && def.pair != Some(pair)
    {
        let part = def.pair.map_or_else(none, |p| p.to_string().into());
        add(
            ["pair", "sep_pair", "pair_core", "pair_part"],
            pair.to_string().into(),
            part,
        );
    }
    args
}

/// EW-CORE-032: a core of a cable whose part defines cable cores (`sections.cable_cores`, FR-CBL-004) that differs
/// from the part's core of the same identification: its colour, shield flag or pair, where the core sets them, its
/// cross-section, or a core identification the part does not define (FR-CHK-032, D-17); and a core of the part the
/// cable lacks. The cable part is the cable's own part where it defines cores; a cable without one is not judged. One
/// finding per conductor: targets the conductor and the part copy, discriminator `core`; one per lacking core: targets
/// the cable and the part copy, discriminator the core's identification. Its fix gives the cable its part again, whose
/// cores it then takes (`part.assign`).
#[derive(Clone, Copy, Debug)]
pub struct CoreDiffersFromPart;

impl Rule for CoreDiffersFromPart {
    fn meta(&self) -> &'static RuleMeta {
        &CORE_DIFFERS_FROM_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, cable) {
            return Vec::new();
        }
        let Some((part_id, part)) = cable_part(q, cable) else {
            return Vec::new();
        };
        let number = part.item.part_number.as_str().to_owned();
        let conductors = conductors_of(q, cable);
        let fix = (ew_derive::counts_cores(&part.item) && cores_fit(q, &conductors, &part.item))
            .then(|| cores_fix(q, cable, part_id));
        let mut out = Vec::new();
        for (id, c) in &conductors {
            let core = ew_derive::core_name(c, &ew_derive::short_names(q));
            let def = part.item.sections.cable_cores.iter().find(|d| d.core == c.core);
            let words = match def {
                None => vec![("form", "foreign".into())],
                Some(def) => {
                    let mut words = core_differences(c, def);
                    if words.is_empty() {
                        continue;
                    }
                    words.push(("form", "differs".into()));
                    words.push(("def", def.core.as_str().into()));
                    words
                }
            };
            let mut f = Finding::new(
                &CORE_DIFFERS_FROM_PART,
                [
                    Target::new(Kind::Conductor, *id),
                    Target::new(Kind::Part, part_id),
                ],
                "core",
                core.clone(),
            )
            .arg("core", core)
            .arg("part", number.clone());
            for member in ["colour", "csa", "kind", "pair"] {
                f = f.arg(member, "no");
            }
            for (name, value) in words {
                f = f.arg(name, value);
            }
            f.fix.clone_from(&fix);
            out.push(f);
        }
        let lacking = (part.item.sections.cable_cores.iter())
            .filter(|d| !conductors.iter().any(|(_, c)| c.core == d.core));
        for def in lacking {
            let core = format!("{} {}", ew_derive::short_names(q)(cable, None), def.core.as_str());
            let mut f = Finding::new(
                &CORE_DIFFERS_FROM_PART,
                [Target::new(Kind::Device, cable), Target::new(Kind::Part, part_id)],
                def.core.as_str(),
                core.clone(),
            )
            .arg("core", core)
            .arg("part", number.clone())
            .arg("form", "lacking");
            f.fix.clone_from(&fix);
            out.push(f);
        }
        out
    }
}

/// Whether the wired conductors of `cable` fit the cores of `part` by [`ew_derive::core_needs`] and
/// [`ew_derive::cable_room`], the count `part.assign` refuses by.
fn cores_fit(q: &Q, conductors: &[(Id<Conductor>, Conductor)], part: &Part) -> bool {
    let mut wired_by_cond: BTreeMap<Id<Conductor>, Vec<Id<Connection>>> = BTreeMap::new();
    for (id, w) in q.connections().iter() {
        if let ConnectionKind::Core(c) = w.kind {
            wired_by_cond.entry(c).or_default().push(id);
        }
    }
    let entries: Vec<(&[Id<Connection>], Option<&str>)> = conductors
        .iter()
        .filter_map(|(id, c)| Some((wired_by_cond.get(id)?.as_slice(), Some(c.core.as_str()))))
        .collect();
    let needs = ew_derive::core_needs(q, &entries);
    ew_derive::cable_room(&part.sections.cable_cores, &needs)
        .short
        .is_none()
}

/// The fix that gives `cable` the part it has again, as the cable's own use names it: the cable takes its cores.
fn cores_fix(q: &Q, cable: Id<Device>, part: Id<Part>) -> QuickFix {
    let variant = (q.devices().get(cable))
        .and_then(|d| d.own_part()?.part.variant.as_ref().map(|v| v.as_str().to_owned()));
    let mut params =
        serde_json::json!({"devices": [cable.to_string()], "part": part.to_string(), "mode": "replace"});
    if let Some(variant) = variant {
        params["variant"] = variant.into();
    }
    QuickFix {
        label: text!("fix-take-part-cores"),
        command: "part.assign".to_owned(),
        params,
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-034

/// EW-CORE-034 "External connection without cable" (doc 15 §4.2): completeness, o r, warning, page.
pub const EXTERNAL_WITHOUT_CABLE: RuleMeta = RuleMeta {
    id: "EW-CORE-034",
    message: key!("rule-ew-core-034"),
    code: "003034",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Page,
    supersedes: &[],
};

/// The device an inside wire end belongs to as the message prints it: a terminal's strip, else the device.
fn inside_device(q: &Q, cp: CpRef) -> Option<Id<Device>> {
    let device = q.functions().get(cp.function)?.device?;
    let strip = q
        .devices()
        .get(device)
        .and_then(|d| d.aspects.terminal.as_ref().map(|t| t.strip));
    Some(strip.unwrap_or(device))
}

/// EW-CORE-034: a wired external connection point (an interruption point with `IpSpec.external`, FR-CBL-015) whose
/// wire is not a cable core (FR-CHK-033, D-19, EF-07). The external points of one page are grouped by the
/// external reference's location: one finding per page and location, "+J-E-206 → 1X1", listing the inside devices
/// (a terminal by its strip) and the wires in natural order; the points of a reference without a location (an address
/// alone, or a far end not known, doc 06 §3.5) by their reference, named by what it prints ("Q4.1 → 1X1") or, printing
/// nothing, as coming from a place not known. An external point without a connection point or a
/// connection is not wired and not reported (EW-CORE-051 owns pairing). Targets: the location node (else the
/// reference) and the wires, which its fix opens the Cable form on; discriminator `external`; shown on the page.
///
/// The single wires from a cabinet to a device of the project outside it are the rule's second form ([`field_pairs`]).
#[derive(Clone, Copy, Debug)]
pub struct ExternalWithoutCable;

/// Where the external points of one finding of [`ExternalWithoutCable`] come from: their reference's location, else
/// their reference.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    Location(Id<StructureNode>),
    Reference(Id<ExternalRef>),
}

impl Rule for ExternalWithoutCable {
    fn meta(&self) -> &'static RuleMeta {
        &EXTERNAL_WITHOUT_CABLE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Page(page) = *scope else {
            return Vec::new();
        };
        let mut ips: BTreeSet<Id<Function>> = BTreeSet::new();
        for r in q.idx().reps_by_page(page) {
            if let Some(rep) = q.reps().get(r) {
                ips.extend(rep.functions.iter().copied());
            }
        }
        let partition = q.get::<PotentialPartition>(());
        let external_refs = q.external_refs();
        // place → (wires at the points, inside devices, wire labels)
        type Group = (Vec<Id<Connection>>, BTreeSet<Id<Device>>, Vec<String>);
        let mut groups: BTreeMap<Place, Group> = BTreeMap::new();
        for f in ips {
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            let FunctionKind::Ip(spec) = &function.kind else {
                continue;
            };
            let Some(location) = spec.external.and_then(|x| {
                let r = external_refs.get(x)?;
                Some(r.location.map_or(Place::Reference(x), Place::Location))
            }) else {
                continue;
            };
            // Only the point's home page reports it (its first representation's page).
            let info = q.get::<IpInfoOf>(f);
            if info.page != Some(page) {
                continue;
            }
            let Some(cp) = info.cp else {
                continue;
            };
            let at = EndpointKey::Cp(cp.function, cp.idx);
            let Some(potential) = partition.potential_at(at).map(|p| p.id) else {
                continue;
            };
            let wires = q.get::<PhysicalWiresOf>(potential);
            for w in &wires.wires {
                let Some(end) = (w.ends.iter()).position(|e| e.kind == EndKind::External && e.cp == cp)
                else {
                    continue;
                };
                // A wire that is not laid needs no cable.
                if w.core.is_some() || ew_derive::not_laid(q, w).is_some() {
                    continue;
                }
                let group = groups.entry(location).or_default();
                let wire = connection_at(w, end);
                if !group.0.contains(&wire) {
                    group.0.push(wire);
                }
                for e in w.ends.iter().filter(|e| e.kind == EndKind::Device) {
                    group.1.extend(inside_device(q, e.cp));
                }
                group.2.push(wire_text(q, w));
            }
        }
        let mut out = Vec::new();
        for (place, (at_points, devices, mut wires)) in groups {
            let (at, target) = match place {
                Place::Location(l) => (location_text(q, l), Target::new(Kind::StructureNode, l)),
                Place::Reference(r) => (
                    Named::from(ew_derive::external_partner_text(q, r)),
                    Target::new(Kind::ExternalRef, r),
                ),
            };
            let mut inside: Vec<String> = devices
                .into_iter()
                .map(|d| cable_text(q, d).to_string())
                .collect();
            sort_natural(&mut inside);
            sort_natural(&mut wires);
            wires.dedup();
            let inside = inside.join(", ");
            // A far end that is not known prints nothing: the connection is named by where it goes.
            let (subject, far) = if at.english().is_empty() {
                (inside.clone(), "unknown")
            } else {
                (format!("{at} → {inside}"), "known")
            };
            let count = if wires.len() == 1 { "one" } else { "many" };
            out.push(
                Finding::new(
                    &EXTERNAL_WITHOUT_CABLE,
                    std::iter::once(target)
                        .chain(at_points.iter().map(|c| Target::new(Kind::Connection, *c))),
                    "external",
                    subject.clone(),
                )
                .arg("form", "external")
                .arg("connection", subject)
                .arg("inside", inside)
                .arg("far", far)
                .arg("wires", wires.join(", "))
                .arg("count", count)
                .keyed_on(&[target])
                .on_page(page)
                .with_fix(cable_fix(&at_points, count)),
            );
        }
        out.extend(field_pairs(q, page));
        out
    }
}

/// The two devices a single wire joins across a cabinet's border, a terminal by its strip: the one in the cabinet and
/// the one outside it.
type Pair = [Id<Device>; 2];

/// The pair the wire `w` joins, with the index of its outside end; `None` for a core, for a wire that is not laid and
/// for one that leaves no cabinet for a device of the project. Of two cabinets the one whose tag prints first is the inside of all their wires.
fn field_pair(q: &Q, w: &PhysicalWire) -> Option<(Pair, usize)> {
    if w.core.is_some() || ew_derive::not_laid(q, w).is_some() {
        return None;
    }
    let leaves = ew_derive::leaves_cabinet(q, w);
    let inside = match leaves {
        [false, false] => return None,
        [true, false] => 0,
        [false, true] => 1,
        [true, true] => {
            let key = |i: usize| {
                let d = inside_device(q, w.ends[i].cp);
                (d.map(|d| ew_mltext::natural_key(&ew_derive::short_tag(q, d))), d)
            };
            usize::from(key(1) < key(0))
        }
    };
    let pair = [
        inside_device(q, w.ends[inside].cp)?,
        inside_device(q, w.ends[1 - inside].cp)?,
    ];
    (pair[0] != pair[1]).then_some((pair, 1 - inside))
}

/// The fix that opens the Cable form on the wires `at`; `count` is `one` where the finding names one wire.
fn cable_fix(at: &[Id<Connection>], count: &str) -> QuickFix {
    QuickFix {
        label: if count == "one" {
            text!("fix-make-cable-one")
        } else {
            text!("fix-make-cable")
        },
        command: "cable.from_wires".to_owned(),
        params: serde_json::json!({
            "wires": at.iter().map(ToString::to_string).collect::<Vec<_>>(),
        }),
    }
}

/// The connection of `w` at its end `i`.
fn connection_at(w: &PhysicalWire, i: usize) -> Id<Connection> {
    let at = if i == 0 {
        w.constituents.first()
    } else {
        w.constituents.last()
    };
    at.copied().unwrap_or(w.id)
}

/// The physical wires of the potentials at `cps`, once each.
fn wires_at(q: &Q, cps: impl Iterator<Item = EndpointKey>) -> BTreeMap<Id<Connection>, PhysicalWire> {
    let partition = q.get::<PotentialPartition>(());
    let potentials: BTreeSet<_> = cps
        .filter_map(|at| partition.potential_at(at).map(|p| p.id))
        .collect();
    potentials
        .into_iter()
        .flat_map(|p| q.get::<PhysicalWiresOf>(p).wires.clone())
        .map(|w| (w.id, w))
        .collect()
}

/// EW-CORE-034 on the field wires of the project itself (doc 08 §7.7): the single wires from a device in a cabinet to one
/// outside it, a terminal by its strip, that are the cores of no cable. One finding per pair of devices across the
/// pages, on the first page in page order that draws one of its wires at the outside device; none for a pair that one
/// protective conductor alone joins. Its fix opens the Cable form on the wires. Targets: the wires and the devices they
/// end at (of a strip those terminals alone); keyed on the pair; discriminator `field`.
///
/// A run reads the potentials of the page's own connections, then those of the outside device of each pair found there:
/// the work grows with the page and the pair, not with the project, but for a potential that runs through all of it.
fn field_pairs(q: &Q, page: Id<Page>) -> Vec<Finding> {
    let connections = q.connections();
    let drawn: BTreeSet<Id<Connection>> = q.idx().connections_by_page(page).collect();
    let ends = (drawn.iter())
        .filter_map(|c| connections.get(*c))
        .flat_map(|c| [&c.a, &c.b])
        .filter_map(EndpointKey::of);
    let here: BTreeSet<Pair> = wires_at(q, ends)
        .values()
        .filter_map(|w| {
            let (pair, outside) = field_pair(q, w)?;
            drawn.contains(&connection_at(w, outside)).then_some(pair)
        })
        .collect();
    if here.is_empty() {
        return Vec::new();
    }
    let order = q.get::<DrawnPageOrder>(());
    let mut out = Vec::new();
    for pair in here {
        let [inside, outside] = pair;
        let index = q.idx();
        let members = index.terminals_of_strip(outside).chain(std::iter::once(outside));
        let cps = members.flat_map(|d| index.functions_of_device(d)).flat_map(|f| {
            let idx: Vec<u16> = q.get::<FunctionCps>(f).iter().map(|c| c.idx).collect();
            idx.into_iter().map(move |i| EndpointKey::Cp(f, i))
        });
        let mut ends: BTreeSet<Id<Device>> = BTreeSet::new();
        // The wires of the pair: how each prints, its connection at the outside device, and its potential there.
        let mut wires: Vec<(String, Id<Connection>, EndpointKey)> = wires_at(q, cps)
            .values()
            .filter_map(|w| {
                let (of, end) = field_pair(q, w)?;
                let cp = w.ends[end].cp;
                (of == pair).then(|| {
                    ends.extend(
                        w.ends
                            .iter()
                            .filter_map(|e| q.functions().get(e.cp.function)?.device),
                    );
                    (
                        wire_text(q, w),
                        connection_at(w, end),
                        EndpointKey::Cp(cp.function, cp.idx),
                    )
                })
            })
            .collect();
        wires.sort_by(|a, b| natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
        let first = wires
            .iter()
            .filter_map(|(_, c, _)| connections.get(*c)?.page)
            .min_by_key(|p| (order.position(PageRef::Drawn(*p)).unwrap_or(usize::MAX), *p));
        if first != Some(page) {
            continue;
        }
        if let [(_, _, at)] = wires[..]
            && (q.get::<PotentialPartition>(()).potential_at(at))
                .is_some_and(|p| final_type(q, p.id) == Some(PotentialType::Pe))
        {
            continue;
        }
        let mut at: Vec<Id<Connection>> = Vec::new();
        for (_, c, _) in &wires {
            if !at.contains(c) {
                at.push(*c);
            }
        }
        let from = device_tag(q, inside);
        let to = match ew_derive::tag_against(q, outside, inside) {
            t if t.is_empty() => device_tag(q, outside),
            t => t.into(),
        };
        let count = if wires.len() == 1 { "one" } else { "many" };
        let mut labels: Vec<String> = wires.into_iter().map(|w| w.0).collect();
        labels.dedup();
        out.push(
            Finding::new(
                &EXTERNAL_WITHOUT_CABLE,
                (ends.into_iter().map(|d| Target::new(Kind::Device, d)))
                    .chain(at.iter().map(|c| Target::new(Kind::Connection, *c))),
                "field",
                List::new(
                    vec![from.clone().into(), to.clone().into()],
                    text!("join-connection"),
                    text!("join-connection"),
                ),
            )
            .arg("form", "field")
            .arg("inside", from)
            .arg("outside", to)
            .arg("count", count)
            .arg("wires", and_listed(labels))
            .keyed_on(&pair.map(|d| Target::new(Kind::Device, d)))
            .on_page(page)
            .with_fix(cable_fix(&at, count)),
        );
    }
    out
}

/// Sorts texts in natural order, then by bytes.
fn sort_natural(items: &mut [String]) {
    items.sort_by(|a, b| natural_cmp(a, b).then_with(|| a.cmp(b)));
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-036

/// EW-CORE-036 "Core assigned twice" (doc 15 §4.2): conflict, p o, error, cable.
pub const CORE_ASSIGNED_TWICE: RuleMeta = RuleMeta {
    id: "EW-CORE-036",
    message: key!("rule-ew-core-036"),
    code: "003036",
    kind: RuleKind::Conflict,
    modes: Modes::letters("po"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// The physical wires that use conductor `core`: the IDs of the wires whose constituents include a connection of
/// kind `Core(core)`, with those connections. Each connection's wire is found through the potential of its first
/// end (a core connection joins its two ends, so both lie in one potential).
fn wires_of_core(q: &Q, core: Id<Conductor>) -> BTreeMap<Id<Connection>, BTreeSet<Id<Connection>>> {
    let partition = q.get::<PotentialPartition>(());
    let mut out: BTreeMap<Id<Connection>, BTreeSet<Id<Connection>>> = BTreeMap::new();
    let mut connections: Vec<Id<Connection>> = q
        .connections()
        .iter()
        .filter(|(_, c)| c.kind == ConnectionKind::Core(core))
        .map(|(id, _)| id)
        .collect();
    connections.sort();
    for id in connections {
        let Some(c) = q.connections().get(id) else {
            continue;
        };
        let potential = [&c.a, &c.b]
            .into_iter()
            .filter_map(EndpointKey::of)
            .find_map(|e| partition.potential_at(e).map(|p| p.id));
        let wire = potential.and_then(|p| {
            q.get::<PhysicalWiresOf>(p)
                .wires
                .iter()
                .find(|w| w.constituents.contains(&id))
                .map(|w| w.id)
        });
        // A connection outside every extracted wire counts as a separate wire.
        out.entry(wire.unwrap_or(id)).or_default().insert(id);
    }
    out
}

/// The EW-CORE-036 finding of a conductor used by more than one physical wire, or `None`.
fn twice_finding(q: &Q, id: Id<Conductor>, c: &Conductor) -> Option<Finding> {
    let wires = wires_of_core(q, id);
    if wires.len() < 2 {
        return None;
    }
    let core = ew_derive::core_name(c, &ew_derive::short_names(q));
    let numbers = q.get::<WireNumbers>(());
    let mut labels: Vec<Named> = wires
        .keys()
        .map(|w| {
            numbers.number(*w).map_or_else(
                || {
                    q.connections()
                        .get(*w)
                        .map(|c| {
                            let end = |e: &ew_schema::Endpoint| {
                                EndpointKey::of(e).map_or_else(
                                    || TextArg::from("?"),
                                    |k| match k {
                                        EndpointKey::Cp(f, i) => {
                                            ew_derive::cp_label(q, CpRef::new(f, i)).into()
                                        }
                                        EndpointKey::Junction(_) => {
                                            ew_derive::text::record_name(ew_schema::Kind::Junction).into()
                                        }
                                    },
                                )
                            };
                            Named::from(wire_ends(end(&c.a), end(&c.b)))
                        })
                        .unwrap_or_else(|| Named::from(String::new()))
                },
                |n| n.label.clone().into(),
            )
        })
        .collect();
    labels.sort_by(|a, b| a.order(b));
    let connections: Vec<Target> = wires
        .values()
        .flatten()
        .map(|c| Target::new(Kind::Connection, *c))
        .collect();
    Some(
        Finding::new(
            &CORE_ASSIGNED_TWICE,
            std::iter::once(Target::new(Kind::Conductor, id)).chain(connections),
            "assigned",
            core.clone(),
        )
        .arg("core", core)
        .arg("count", wires.len().to_string())
        .arg("wires", listed(labels))
        .keyed_on(&[Target::new(Kind::Conductor, id)]),
    )
}

/// EW-CORE-036: a cable core assigned to two or more physical wires (invariant CI-05, doc 08 §2.4; FR-CBL-003,
/// FR-CBL-011). Constituents of one physical wire (both legs of an interruption-point pair, a star feed arm) may
/// share the core. Since every assignment names one core, "more assignments than cores" is the same condition
/// counted per cable. One finding per conductor: the conductor and the connections that assign it as targets, the
/// fingerprint keyed on the conductor, discriminator `assigned`. Prevent mode refuses a batch that assigns a touched
/// connection's core to a second wire; online mode reports what a lenient import holds.
#[derive(Clone, Copy, Debug)]
pub struct CoreAssignedTwice;

impl Rule for CoreAssignedTwice {
    fn meta(&self) -> &'static RuleMeta {
        &CORE_ASSIGNED_TWICE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        conductors_of(q, cable)
            .iter()
            .filter_map(|(id, c)| twice_finding(q, *id, c))
            .collect()
    }

    fn prevent(&self, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
        let mut cores: BTreeSet<Id<Conductor>> = BTreeSet::new();
        for id in touched_ids::<Connection>(touched, Kind::Connection) {
            if let Some(ConnectionKind::Core(k)) = after.connections().get(id).map(|c| c.kind.clone()) {
                cores.insert(k);
            }
        }
        let mut out = Vec::new();
        for core in cores {
            let Some(c) = after.conductors().get(core).map(|c| Conductor::clone(c)) else {
                continue;
            };
            let Some(finding) = twice_finding(after, core, &c) else {
                continue;
            };
            let before_wires = before
                .conductors()
                .get(core)
                .map_or(0, |_| wires_of_core(before, core).len());
            if wires_of_core(after, core).len() > before_wires.max(1) {
                out.push(finding);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-037

/// EW-CORE-037 "Shield not connected" (doc 15 §4.2): completeness, o, warning, cable.
pub const SHIELD_NOT_CONNECTED: RuleMeta = RuleMeta {
    id: "EW-CORE-037",
    message: key!("rule-ew-core-037"),
    code: "003037",
    kind: RuleKind::Completeness,
    modes: Modes::letters("o"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// EW-CORE-037: a shield conductor (`Conductor.shield`) that no connection assigns, so it is connected at neither
/// end (FR-CBL-007). A shield connection always has two ends in the model; a shield laid on at one end only is drawn
/// as a core connection to that end's CP and counts as connected. Only a cable wired core by core is judged: one with
/// at least one conductor assigned; a cable drawn as a whole (single-line, FR-CBL-008), whose cores no connection
/// names, has no modelled shield connection either. One finding per shield: target the conductor, discriminator
/// `shield`.
#[derive(Clone, Copy, Debug)]
pub struct ShieldNotConnected;

impl Rule for ShieldNotConnected {
    fn meta(&self) -> &'static RuleMeta {
        &SHIELD_NOT_CONNECTED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        let shields: Vec<(Id<Conductor>, Conductor)> = conductors_of(q, cable)
            .into_iter()
            .filter(|(_, c)| c.shield)
            .collect();
        if shields.is_empty() {
            return Vec::new();
        }
        let used: BTreeSet<Id<Conductor>> = q
            .connections()
            .iter()
            .filter_map(|(_, c)| match c.kind {
                ConnectionKind::Core(k) => Some(k),
                _ => None,
            })
            .collect();
        // A cable none of whose conductors is assigned is drawn as a whole (single-line, FR-CBL-008): its cores'
        // connections are not modelled, so its shield is not judged (doc 08 §8.1: 0).
        let wired = q.idx().conductors_of_cable(cable).any(|c| used.contains(&c));
        if !wired {
            return Vec::new();
        }
        shields
            .into_iter()
            .filter(|(id, _)| !used.contains(id))
            .map(|(id, c)| {
                let core = ew_derive::core_name(&c, &ew_derive::short_names(q));
                Finding::new(
                    &SHIELD_NOT_CONNECTED,
                    [Target::new(Kind::Conductor, id)],
                    "shield",
                    core.clone(),
                )
                .arg("core", core)
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-038

/// EW-CORE-038 "Pre-assembled cable from the reel" (doc 15 §4.2): conflict, o r, info, cable.
pub const PRE_ASSEMBLED_BY_THE_METRE: RuleMeta = RuleMeta {
    id: "EW-CORE-038",
    message: key!("rule-ew-core-038"),
    code: "003038",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// EW-CORE-038: a pre-assembled cable ([`ew_derive::pre_assembled`]: ticked, or its length its part's) whose part is sold
/// by the metre. The lists leave out its cut, its gland and the ends at its device, which a cable from the reel needs.
/// Its fix opens the Cable form on the cable's cores, where it has any. Targets: the cable and the part copy, keyed on
/// the cable; discriminator `metre`.
#[derive(Clone, Copy, Debug)]
pub struct PreAssembledByTheMetre;

impl Rule for PreAssembledByTheMetre {
    fn meta(&self) -> &'static RuleMeta {
        &PRE_ASSEMBLED_BY_THE_METRE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, cable) || !ew_derive::pre_assembled(q, cable) {
            return Vec::new();
        }
        let Some(part) = ew_derive::part_by_the_metre(q, cable) else {
            return Vec::new();
        };
        let ticked = (q.devices().get(cable))
            .and_then(|d| d.aspects.cable.as_ref())
            .is_some_and(|c| c.pre_assembled);
        let tag = device_tag(q, cable);
        let finding = Finding::new(
            &PRE_ASSEMBLED_BY_THE_METRE,
            [Target::new(Kind::Device, cable), Target::new(Kind::Part, part.id)],
            "metre",
            tag.clone(),
        )
        .arg("cable", tag)
        .arg("part", part.item.part_number.as_str())
        .arg("by", if ticked { "tick" } else { "length" })
        .keyed_on(&[Target::new(Kind::Device, cable)]);
        vec![match open_cable(q, cable) {
            Some(fix) => finding.with_fix(fix),
            None => finding,
        }]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-024

/// EW-POT-024 "Cable cores too small or without a cross-section" (doc 15 §4.3): safety, o r, warning, cable.
pub const CORES_BELOW_PROTECTION: RuleMeta = RuleMeta {
    id: "EW-POT-024",
    message: key!("rule-ew-pot-024"),
    code: "005024",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Cable,
    supersedes: &[],
};

/// What a core falls short of: its effective size (`None` where none is given), the size needed, the current and the
/// device that protects its wire.
type Shortfall = (Option<Csa>, Csa, Dec3, ew_derive::Protector);

/// EW-POT-024: a cable with a core whose effective cross-section (`WirePropsOf`) is below what the rating of the device
/// that protects its wire needs by the current table, or missing above the table's first row, read as EW-POT-022 reads a
/// wire's size set by hand (`required_rating`, `csa_short_of`): a core takes its size from the cable a person chose, not
/// from the rating, so nothing else says it is too small or unchecked. One finding per cable for its thin cores and one
/// for its cores without a size, each on the core that falls furthest short (the first in printed order of equal ones),
/// whatever the number of its cores and their potentials; it names every core that matches behind the same device, a PE
/// core alone too. A core without a wire that is laid ([`ew_derive::not_laid`]) or without a rated device before it is
/// not judged, nor is the shield. For a
/// missing size the discriminator is `csa_unknown`, so waiving it hides no thin core; with a part it points to
/// `sections.cable_cores[].csa` for Edit part… (no quick fix), without a part its fix opens `part.choose`. A sized core
/// that is too small uses `csa` and `part.choose`.
#[derive(Clone, Copy, Debug)]
pub struct CoresBelowProtection;

impl Rule for CoresBelowProtection {
    fn meta(&self) -> &'static RuleMeta {
        &CORES_BELOW_PROTECTION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        let cores: Vec<(Id<Conductor>, String)> = (conductors_of(q, cable).into_iter())
            .filter(|(_, c)| !c.shield)
            .map(|(id, c)| (id, c.core.to_string()))
            .collect();
        let mut short: Vec<(String, Shortfall)> = Vec::new();
        for (core, name) in cores {
            for w in wires_of_core(q, core).into_keys() {
                let potential = (q.connections().get(w))
                    .and_then(|c| [&c.a, &c.b].into_iter().find_map(EndpointKey::of))
                    .and_then(|e| potential_id_at(q, e));
                let Some(p) = potential else { continue };
                let wires = q.get::<PhysicalWiresOf>(p);
                let Some(wire) = wires.wires.iter().find(|x| x.id == w) else {
                    continue;
                };
                // A core of a cable that is not fitted, or to a device that is not.
                if ew_derive::not_laid(q, wire).is_some() {
                    continue;
                }
                let Some(ew_derive::Protection { current, by, .. }) = required_rating(q, p, wire) else {
                    continue;
                };
                let csa = q
                    .get::<WirePropsOf>(p)
                    .wires
                    .get(&w)
                    .and_then(|props| props.csa.as_ref().map(|c| c.value.clone()));
                let area = match &csa {
                    Some(c) => match c.area_mm2() {
                        Some(a) => a,
                        None => continue,
                    },
                    None => Dec3::ZERO,
                };
                let Some(needed) = csa_short_of(area, current) else {
                    continue;
                };
                short.push((name.clone(), (csa, needed, current, by)));
            }
        }
        // Thin cores and cores without a size are two findings: neither hides the other, nor does its waiver.
        let mut out = Vec::new();
        for unknown in [false, true] {
            let mut worst: Option<&Shortfall> = None;
            for s in short.iter().map(|(_, s)| s).filter(|s| s.0.is_none() == unknown) {
                if worst.is_none_or(|w| s.1.area_mm2() > w.1.area_mm2()) {
                    worst = Some(s);
                }
            }
            let Some(worst) = worst else {
                continue;
            };
            let mut cores: Vec<String> = (short.iter().filter(|(_, s)| s == worst))
                .map(|(name, _)| name.clone())
                .collect();
            cores.dedup();
            let (size, needed, current, by) = worst;
            let tag = device_tag(q, cable);
            let (disc, form) = if unknown {
                ("csa_unknown", "unknown")
            } else {
                ("csa", "small")
            };
            let mut finding = Finding::new(
                &CORES_BELOW_PROTECTION,
                [Target::new(Kind::Device, cable)],
                disc,
                tag.clone(),
            )
            .arg("form", form)
            .arg("cable", tag)
            .arg("count", if cores.len() == 1 { "one" } else { "many" })
            .arg("cores", and_listed(cores))
            .arg("needed", csa_with_unit(needed).unwrap_or_default())
            .arg("current", current.to_string())
            .arg("device", by.words(q));
            if let Some(size) = size {
                finding = finding
                    .arg("size", csa_with_unit(size).unwrap_or_default())
                    .with_fix(QuickFix {
                        label: text!("fix-choose-part"),
                        command: "part.choose".to_owned(),
                        params: serde_json::json!({ "cable": cable.to_string() }),
                    });
            } else if let Some(use_part) = q.devices().get(cable).and_then(|d| d.own_part()) {
                finding = finding.lacking(Some(ew_derive::part_fields::PartLack {
                    copy: use_part.part.copy,
                    field: "sections.cable_cores[].csa",
                }));
            } else {
                finding = finding.with_fix(QuickFix {
                    label: text!("fix-choose-part"),
                    command: "part.choose".to_owned(),
                    params: serde_json::json!({ "cable": cable.to_string() }),
                });
            }
            out.push(finding);
        }
        out
    }
}

/// The fix that opens the Cable form on the cores of `cable`; `None` where none is wired.
pub(crate) fn open_cable(q: &Q, cable: Id<Device>) -> Option<QuickFix> {
    let cores: BTreeSet<Id<Conductor>> = conductors_of(q, cable).into_iter().map(|c| c.0).collect();
    let mut wires: Vec<Id<Connection>> = (q.connections().iter())
        .filter(|(_, c)| matches!(c.kind, ConnectionKind::Core(k) if cores.contains(&k)))
        .map(|(id, _)| id)
        .collect();
    wires.sort();
    (!wires.is_empty()).then(|| QuickFix {
        label: text!("fix-open-cable"),
        command: "cable.from_wires".to_owned(),
        params: serde_json::json!({
            "wires": wires.iter().map(ToString::to_string).collect::<Vec<_>>(),
        }),
    })
}
