// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-POT rules of the earth (doc 15 §4.3; content in doc 08 §8.1): EW-POT-002 (a PELV or SELV potential's
//! bond), EW-POT-003 (an FE pin on PE), EW-POT-006 (PE undersized, with its sizing table), EW-POT-008 (PE island) and
//! EW-POT-026 (an earth that a device's clamp carries on).

use super::*;
use ew_derive::layout::{carries_earth, is_earthing};

use crate::rules::system::{SHOWN_DEVICES, counted, named, one_or_many};

// ---------------------------------------------------------------------------------------------------------
// EW-POT-002

/// EW-POT-002 "PELV or SELV bonding" (doc 15 §4.3): safety, o r, error, potential.
pub const PELV_SELV_BONDING: RuleMeta = RuleMeta {
    id: "EW-POT-002",
    message: key!("rule-ew-pot-002"),
    code: "005002",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
};

/// EW-POT-002: a PELV potential without exactly one 0 V–PE bond, a SELV potential with any (FR-CHK-028,
/// doc 08 §3.7).
///
/// - **The bonds** are the `Pelv0vPe` bonds that end at the potential: the declared ones (Draw ▸ Connect ▸ Bond) and
///   the drawn ones, a wire drawn from a 0 V point to an earth point (doc 08 §3.7), each one bond.
/// - **PELV.** A 0 V potential (type M or L−: its own type, else the type of its flow, or one of its definitions
///   declares it) is PELV when it or one of its definitions declares `env.earthing = pelv` or a bond ends at it; it
///   must have exactly one bond. None (the bond replaced by a plain wire that merges 0V into PE, D-22) or two are one
///   finding, discriminator `pelv`.
/// - **SELV.** A potential that declares `env.earthing = selv` (itself or a definition) must have no bond; one or
///   more are one finding, discriminator `selv`.
///
/// Targets: the potential's (see `potential_targets`) and the bonds counted (a drawn bond by its wire). The bonds and
/// the potential are read as
/// their own parts of the partition (`BondsOf`), so a topology change elsewhere does not re-run the rule.
#[derive(Clone, Copy, Debug)]
pub struct PelvSelvBonding;

impl Rule for PelvSelvBonding {
    fn meta(&self) -> &'static RuleMeta {
        &PELV_SELV_BONDING
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        let attrs = q.get::<PotentialAttrsOf>(p);
        let earthing = attrs.env.as_ref().and_then(|e| e.value.earthing.clone());
        let ptype = attrs.ptype.as_ref().map(|a| a.value.clone()).or_else(|| {
            q.get::<PotentialFlow>(p)
                .as_ref()
                .as_ref()
                .and_then(|e| e.ptype.as_ref().map(|a| a.value.clone()))
        });
        // The 0 V–PE bonds: the declared ones and the drawn ones (a wire from a 0 V point to an earth point, doc 08
        // §3.7), each targeted by its record or, drawn, by its wire.
        let all = bonds_of_potential(q, p);
        // Wires drawn from this 0 V to functional earth: the 0 V is earthed, but for function, not protection.
        let functional: Vec<Target> = all
            .iter()
            .filter(|b| b.drawn && b.kind == BondKind::Equipotential && b.a == Some(p))
            .filter_map(|b| b.via.map(|v| Target::new(Kind::Connection, v)))
            .collect();
        let bonds: Vec<Target> = all
            .into_iter()
            .filter(|b| b.kind == BondKind::Pelv0vPe)
            .map(|b| match (b.drawn, b.via) {
                (true, Some(via)) => Target::new(Kind::Connection, via),
                _ => Target::new(Kind::Bond, b.bond),
            })
            .collect();
        // The definitions of the potential: a plain wire that merges 0V into PE (D-22) leaves one potential
        // whose type is the first definition's, but the 0 V definition still declares an M-type PELV circuit.
        let defs = potential_part(q, p)
            .get(p)
            .map(|x| x.defs.clone())
            .unwrap_or_default();
        let declared = |pred: &dyn Fn(&ew_schema::PotentialDef) -> bool| {
            defs.iter()
                .filter_map(|d| q.potential_defs().get(*d))
                .any(|d| pred(d))
        };
        let zero_volt =
            |t: Option<&PotentialType>| matches!(t, Some(PotentialType::M | PotentialType::LMinus));
        let m_type = zero_volt(ptype.as_ref()) || declared(&|d| zero_volt(d.ptype.as_ref()));
        let earthed = |e: PotentialEarthing| {
            earthing.as_ref() == Some(&e) || declared(&|d| d.env.earthing.as_ref() == Some(&e))
        };
        let pelv =
            m_type && (earthed(PotentialEarthing::Pelv) || !bonds.is_empty() || !functional.is_empty());
        let selv = earthed(PotentialEarthing::Selv);
        let discriminator = if pelv && bonds.len() != 1 {
            "pelv"
        } else if selv && !bonds.is_empty() {
            "selv"
        } else {
            return Vec::new();
        };
        let pt = potential_targets(q, p);
        // A 0 V joined to PE without a bond (one potential with a PE definition or pin) is told to declare it.
        let joined = declared(&|d| d.ptype == Some(PotentialType::Pe)) || zero_volt_meets_pe(q, p);
        let count = match bonds.len() {
            0 if !functional.is_empty() => "functional",
            0 if joined => "joined",
            0 => "none",
            1 => "one",
            _ => "some",
        };
        vec![
            pt.finding(
                &PELV_SELV_BONDING,
                &[bonds.as_slice(), functional.as_slice()].concat(),
                format!("{discriminator}{}", pt.suffix),
                potential_name(q, p),
            )
            .arg("form", discriminator)
            .arg("potential", potential_name(q, p))
            .arg("count", bonds.len().to_string())
            .arg("bonds", count),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-003

/// EW-POT-003 "FE pin on PE" (doc 15 §4.3): conflict, o r, warning, potential.
pub const FE_PIN_ON_PE: RuleMeta = RuleMeta {
    id: "EW-POT-003",
    message: key!("rule-ew-pot-003"),
    code: "005003",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
};

/// EW-POT-003: a connection point with the role FE on a PE (or PEN) potential without an FE–PE bond at it (doc 08
/// §8.1, FR-CHK-030, D-16). An FE role on a PE potential is compatible as a type (doc 08 §3.7), so it is this
/// warning, not EW-POT-001: functional earth should reach PE through a declared `fe_pe` bond. One finding per CP,
/// target its function, discriminator `fe:<idx>`; EW-PLC-013 supersedes it for PLC supply CPs at 1.0.
#[derive(Clone, Copy, Debug)]
pub struct FePinOnPe;

impl Rule for FePinOnPe {
    fn meta(&self) -> &'static RuleMeta {
        &FE_PIN_ON_PE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        if !matches!(final_type(q, p), Some(PotentialType::Pe | PotentialType::Pen)) {
            return Vec::new();
        }
        let part = potential_part(q, p);
        let Some(potential) = part.get(p) else {
            return Vec::new();
        };
        let name = potential_name(q, p);
        let mut out = Vec::new();
        for cp in &potential.cps {
            if potential.ips.binary_search(&cp.function).is_ok() {
                continue;
            }
            if cp_of(q, *cp).and_then(|c| c.potential_role) != Some(PotentialType::Fe) {
                continue;
            }
            let bonded = q
                .idx()
                .bonds_at(cp.key())
                .filter_map(|b| q.bonds().get(b))
                .any(|b| b.kind == BondKind::FePe);
            if bonded {
                continue;
            }
            let label = cp_label(q, *cp);
            let pin = PinWords::of(q, *cp);
            out.push(
                pin.args(Finding::new(
                    &FE_PIN_ON_PE,
                    [Target::new(Kind::Function, cp.function)],
                    format!("fe:{}", cp.idx),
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
// EW-POT-006: PE sizing

/// EW-POT-006 "PE undersized" (doc 15 §4.3): safety, o r, error, potential.
pub const PE_UNDERSIZED: RuleMeta = RuleMeta {
    id: "EW-POT-006",
    message: key!("rule-ew-pot-006"),
    code: "005006",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
};

/// The rule data of EW-POT-006 (`data/pe_sizing.toml`).
pub(crate) const PE_SIZING_TOML: &str = include_str!("../../../data/pe_sizing.toml");

/// One row of the PE sizing table: up to which line cross-section it applies, and the PE it requires.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SizingRow {
    up_to: Option<Dec3>,
    pe: PeRule,
}

/// The minimum PE of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeRule {
    /// Equal to the line cross-section.
    Same,
    /// Half of it.
    Half,
    /// A fixed value.
    Fixed(Dec3),
}

/// The PE sizing data pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeSizing {
    /// Whether a person checked the values against the standards (NFR-COMP-05).
    pub verified: bool,
    /// The clauses the table implements (cited, not reproduced).
    pub source: String,
    /// The potential types whose wires are line conductors.
    pub line_types: Vec<PotentialType>,
    rows: Vec<SizingRow>,
}

impl PeSizing {
    /// The minimum PE cross-section (mm²) for a largest line cross-section `s` (mm²).
    pub fn required(&self, s: Dec3) -> Option<Dec3> {
        let row = self.rows.iter().find(|r| r.up_to.is_none_or(|u| s <= u))?;
        match row.pe {
            PeRule::Same => Some(s),
            PeRule::Half => s.checked_div(Dec3::from_int(2)?),
            PeRule::Fixed(v) => Some(v),
        }
    }
}

/// The shipped PE sizing data (`data/pe_sizing.toml`), parsed once.
///
/// # Panics
///
/// When the shipped file does not parse; a unit test parses it, so a release cannot ship a broken one.
pub fn pe_sizing() -> &'static PeSizing {
    pe_sizing_data().expect("data/pe_sizing.toml parses")
}

/// The shipped PE sizing data, parsed once, or why it does not load (a build defect: EW-POT-006 then panics and the
/// engine reports EW-CORE-083).
pub fn pe_sizing_data() -> Result<&'static PeSizing, &'static str> {
    static DATA: OnceLock<Result<PeSizing, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_pe_sizing(PE_SIZING_TOML))
        .as_ref()
        .map_err(String::as_str)
}

/// Parses a PE sizing table.
fn parse_pe_sizing(text: &str) -> Result<PeSizing, String> {
    let v: toml::Value = toml::from_str(text).map_err(|e| e.to_string())?;
    let verified = v
        .get("verified")
        .and_then(toml::Value::as_bool)
        .ok_or("`verified` is missing")?;
    let source = v
        .get("source")
        .and_then(toml::Value::as_str)
        .ok_or("`source` is missing")?
        .to_owned();
    let line_types = v
        .get("line_types")
        .and_then(toml::Value::as_array)
        .ok_or("`line_types` is missing")?
        .iter()
        .map(|t| {
            t.as_str()
                .and_then(|s| serde_json::from_value::<PotentialType>(serde_json::json!(s)).ok())
                .ok_or_else(|| format!("line type {t} is no potential type"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let dec = |s: &str| s.parse::<Dec3>().map_err(|e| format!("{s}: {e}"));
    let mut rows = Vec::new();
    for r in v
        .get("rows")
        .and_then(toml::Value::as_array)
        .ok_or("`rows` is missing")?
    {
        let up_to = match r.get("up_to_mm2").and_then(toml::Value::as_str) {
            Some(s) => Some(dec(s)?),
            None => None,
        };
        let pe = match r.get("pe").and_then(toml::Value::as_str) {
            Some("s") => PeRule::Same,
            Some("half") => PeRule::Half,
            Some(s) => PeRule::Fixed(dec(s)?),
            None => return Err("a row without `pe`".to_owned()),
        };
        rows.push(SizingRow { up_to, pe });
    }
    if rows.last().is_none_or(|r| r.up_to.is_some()) {
        return Err("the last row must cover every larger cross-section".to_owned());
    }
    Ok(PeSizing {
        verified,
        source,
        line_types,
        rows,
    })
}

/// The cross-section's area in mm², in whatever unit it is given ([`Csa::area_mm2`]).
fn mm2(c: &Csa) -> Option<Dec3> {
    c.area_mm2()
}

/// EW-POT-006: a PE wire whose cross-section is below what the sizing table requires for its associated line
/// conductors (doc 08 §8.2, FR-CHK-020, STD M-04, D-38).
///
/// - **Associated line conductors**, at each device end of the PE wire: at a terminal end, the line-type wires on
///   the same side of the same strip; at a device end, the line-type wires on the device's CPs. A line-type wire
///   is one whose potential's final type is one of the table's `line_types` (L, L1, L2, L3; L+ excluded). A wire that
///   is not laid ([`ew_derive::not_laid`]) is neither the PE wire judged nor a line conductor.
/// - **Rule.** The largest associated line cross-section S (mm²) gives the minimum PE from `data/pe_sizing.toml`
///   (equal up to 16 mm², then 16, then S/2). Cross-sections in AWG or kcmil are not compared.
/// - **Unverified data** (NFR-COMP-05): while the table is `verified = false`, the message says so.
/// - One finding per PE wire at the end with the largest requirement, target the wire's carrier connection.
#[derive(Clone, Copy, Debug)]
pub struct PeUndersized;

impl Rule for PeUndersized {
    fn meta(&self) -> &'static RuleMeta {
        &PE_UNDERSIZED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        if final_type(q, p) != Some(PotentialType::Pe) {
            return Vec::new();
        }
        let table = pe_sizing();
        let mut out = Vec::new();
        for (w, props) in owned_wires(q, p) {
            if w.bond.is_some() || ew_derive::not_laid(q, &w).is_some() {
                continue;
            }
            let Some(pe) = props.csa.as_ref().and_then(|c| mm2(&c.value)) else {
                continue;
            };
            // The end with the largest requirement; ties by the end's printed text.
            let mut worst: Option<(Dec3, Dec3, String)> = None;
            for end in &w.ends {
                if end.kind != EndKind::Device {
                    continue;
                }
                let Some((line, at)) = associated_line(q, table, end.cp, w.id) else {
                    continue;
                };
                let Some(required) = table.required(line) else {
                    continue;
                };
                let better = match &worst {
                    None => true,
                    Some((r, _, t)) => required > *r || (required == *r && natural_cmp(&at, t).is_lt()),
                };
                if better {
                    worst = Some((required, line, at));
                }
            }
            let Some((required, line, at)) = worst else {
                continue;
            };
            if pe >= required {
                continue;
            }
            let text = wire_text(q, &w);
            out.push(
                Finding::new(
                    &PE_UNDERSIZED,
                    [Target::new(Kind::Connection, w.id)],
                    "",
                    text.clone(),
                )
                .arg("wire", text)
                .arg(
                    "pe",
                    props
                        .csa
                        .as_ref()
                        .and_then(|c| csa_with_unit(&c.value))
                        .unwrap_or_default(),
                )
                .arg("required", required.to_string())
                .arg("line", line.to_string())
                .arg("at", at)
                .arg("verified", if table.verified { "yes" } else { "no" }),
            );
        }
        out
    }
}

/// The largest line cross-section (mm²) associated with the PE wire `pe_wire` at its end `cp` (see [`PeUndersized`]),
/// with the printed text of where: the strip at a terminal end, the device's tag at a device end.
fn associated_line(q: &Q, table: &PeSizing, cp: CpRef, pe_wire: Id<Connection>) -> Option<(Dec3, String)> {
    let device = q.functions().get(cp.function)?.device?;
    let dev = q.devices().get(device)?;
    let tag = |d: Id<Device>| {
        q.get::<DeviceTag>(d)
            .as_ref()
            .as_ref()
            .map(|t| t.short())
            .unwrap_or_else(|| "?".to_owned())
    };
    // The candidate CPs and the text of the place.
    let (cps, at): (Vec<CpRef>, String) = match &dev.aspects.terminal {
        Some(t) => {
            let side = cp_of(q, cp).and_then(|c| c.side);
            let cps = q
                .idx()
                .terminals_of_strip(t.strip)
                .flat_map(|term| q.idx().functions_of_device(term).collect::<Vec<_>>())
                .flat_map(|f| {
                    q.get::<FunctionCps>(f)
                        .iter()
                        .filter(|c| c.side == side)
                        .map(|c| CpRef::new(f, c.idx))
                        .collect::<Vec<_>>()
                })
                .collect();
            (cps, tag(t.strip))
        }
        None => {
            let cps = q
                .idx()
                .functions_of_device(device)
                .flat_map(|f| {
                    q.get::<FunctionCps>(f)
                        .iter()
                        .map(|c| CpRef::new(f, c.idx))
                        .collect::<Vec<_>>()
                })
                .collect();
            (cps, tag(device))
        }
    };
    let partition = q.get::<PotentialPartition>(());
    let mut largest: Option<Dec3> = None;
    let mut seen: BTreeSet<Id<Connection>> = BTreeSet::new();
    for c in cps {
        let Some(potential) = partition.potential_at(c.key()) else {
            continue;
        };
        let line = final_type(q, potential.id).is_some_and(|t| table.line_types.contains(&t));
        if !line {
            continue;
        }
        let wires = q.get::<PhysicalWiresOf>(potential.id);
        for conn in q.idx().connections_at(c.key()) {
            for (wire, props) in q.get::<ConnWireProps>(conn).iter() {
                if *wire == pe_wire || !seen.insert(*wire) {
                    continue;
                }
                // A line conductor that is not laid carries nothing to size the PE for.
                if (wires.wires.iter()).any(|w| w.id == *wire && ew_derive::not_laid(q, w).is_some()) {
                    continue;
                }
                if let Some(s) = props.csa.as_ref().and_then(|x| mm2(&x.value)) {
                    largest = Some(largest.map_or(s, |l| l.max(s)));
                }
            }
        }
    }
    largest.map(|l| (l, at))
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-008

/// EW-POT-008 "PE island" (doc 15 §4.3): conflict, o r, warning, project.
pub const PE_ISLAND: RuleMeta = RuleMeta {
    id: "EW-POT-008",
    message: key!("rule-ew-pot-008"),
    code: "005008",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
};

/// EW-POT-008 (doc 08 §8.1, FR-CHK-055), both halves:
///
/// - **A rail-bonded terminal without a location**, from the `rail_terminal` notes (the terminal joins no location
///   PE node; only in a project with two or more own locations, else it joins the implicit main
///   location). One finding per terminal, target the terminal.
/// - **A PE that ends nowhere**: of the PE potentials (final type PE) with a member CP of a device in one location
///   (its own location; without one, the location its rail would join, `device_location`), every one that holds an
///   earth symbol (a FnDef of category `EarthingBar/<kind>/Point`) or the incoming PE (an external interruption
///   point) reaches the location's earth: together they are one network, since an earth symbol stands for a wire to
///   the cabinet's earth. Every other PE potential of a location with two or more networks is one finding: it is
///   named by its first device CP in printed order and that CP's page, targets the location node and the
///   potential's targets, keyed on the node and the potential's identity, discriminator `island` (plus the
///   potential's suffix). Clearing `rail_bonded` on a strip whose PE reaches no earth otherwise gives one, naming
///   that strip's PE (D-21, MVP part). The PE pins of one device, its two earth screws, are one piece of metal, so
///   the PE potentials at them count as one: one of them that reaches the earth earths the others.
#[derive(Clone, Copy, Debug)]
pub struct PeIsland;

impl Rule for PeIsland {
    fn meta(&self) -> &'static RuleMeta {
        &PE_ISLAND
    }

    /// A device without a location, in a project of two or more, joins no location's earth: its PE is not judged.
    fn needs(&self) -> &'static [crate::rule::Need] {
        &[crate::rule::Need::Location]
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (id, device) in q.devices().iter() {
            if !device.aspects.terminal.as_ref().is_some_and(|t| t.rail_bonded) {
                continue;
            }
            let rail = q.get::<RailTerminalOf>(id);
            for note in &rail.notes {
                if let DeriveNote::Connectivity {
                    code: "EW-POT-008",
                    fact,
                    ..
                } = note
                {
                    // Worded from the terminal and the number of the project's own locations.
                    let tag = full_tag(q, id, text!("word-terminal"));
                    let locations = match fact {
                        NoteFact::RailWithoutLocation { locations } => locations.to_string(),
                        _ => String::new(),
                    };
                    out.push(
                        Finding::new(&PE_ISLAND, [Target::new(Kind::Device, id)], "", tag.clone())
                            .arg("form", "terminal")
                            .arg("terminal", tag)
                            .arg("locations", locations),
                    );
                }
            }
        }
        out.extend(pe_islands(q));
        out
    }
}

/// The PE-island half of EW-POT-008 (see [`PeIsland`]).
fn pe_islands(q: &Q) -> Vec<Finding> {
    let partition = q.get::<PotentialPartition>(());
    let mut by_location: BTreeMap<RailLocation, BTreeSet<PotentialId>> = BTreeMap::new();
    let mut located: BTreeMap<Id<Device>, Option<RailLocation>> = BTreeMap::new();
    // The PE potentials that reach the location's earth: an earth symbol, or the incoming PE (an external point).
    let mut earthed: BTreeSet<PotentialId> = BTreeSet::new();
    let mut at_pins: BTreeMap<Id<Device>, BTreeSet<PotentialId>> = BTreeMap::new();
    for potential in partition.potentials() {
        if final_type(q, potential.id) != Some(PotentialType::Pe) {
            continue;
        }
        for cp in &potential.cps {
            let Some(function) = q.functions().get(cp.function) else {
                continue;
            };
            let earth_point = q
                .fndefs()
                .get(function.def)
                .is_some_and(|d| ew_derive::layout::is_earth_point(&d.item.category));
            let incoming = matches!(&function.kind, FunctionKind::Ip(ip) if ip.external.is_some());
            if earth_point || incoming {
                earthed.insert(potential.id);
            }
            let Some(device) = function.device else {
                continue;
            };
            let role = |c: &&ew_derive::Cp| c.idx == cp.idx && c.potential_role == Some(PotentialType::Pe);
            if q.get::<FunctionCps>(cp.function).iter().any(|c| role(&c)) {
                at_pins.entry(device).or_default().insert(potential.id);
            }
            let location = *located
                .entry(device)
                .or_insert_with(|| device_location(q, device));
            if let Some(location) = location {
                by_location.entry(location).or_default().insert(potential.id);
            }
        }
    }
    // The first of the potentials that the PE pins of devices join with one.
    let mut first: BTreeMap<PotentialId, PotentialId> = BTreeMap::new();
    let one =
        |first: &BTreeMap<PotentialId, PotentialId>, p: PotentialId| first.get(&p).copied().unwrap_or(p);
    for joined in at_pins.into_values().filter(|j| j.len() > 1) {
        let had: BTreeSet<PotentialId> = joined.iter().map(|p| one(&first, *p)).collect();
        let Some(new) = had.first().copied() else { continue };
        for p in first.values_mut().filter(|p| had.contains(p)) {
            *p = new;
        }
        first.extend(joined.into_iter().chain(had).map(|p| (p, new)));
    }
    let earthed: BTreeSet<PotentialId> = earthed.into_iter().map(|p| one(&first, p)).collect();
    let mut out = Vec::new();
    for (location, potentials) in by_location {
        // Every earthed network of the location is the location's earth: one network.
        let (earth, islands): (Vec<PotentialId>, Vec<PotentialId>) = potentials
            .into_iter()
            .partition(|p| earthed.contains(&one(&first, *p)));
        // One finding for the potentials that are one, at the point that prints first.
        let mut named: BTreeMap<PotentialId, (PotentialId, (String, String))> = BTreeMap::new();
        for p in islands {
            let Some(at) = first_point(q, &partition, p) else {
                continue;
            };
            let earlier = |had: &(String, String)| natural_cmp(&at.0, &had.0).is_lt();
            let key = one(&first, p);
            if named.get(&key).is_none_or(|(_, had)| earlier(had)) {
                named.insert(key, (p, at));
            }
        }
        let islands: BTreeMap<PotentialId, (String, String)> = named.into_values().collect();
        if islands.len() + usize::from(!earth.is_empty()) < 2 {
            continue;
        }
        let (node, text): (Option<Id<StructureNode>>, Named) = match location {
            RailLocation::Node(n) => (Some(n), location_text(q, n)),
            RailLocation::Main => (None, "the main location".into()),
        };
        for (p, (at, page)) in islands {
            let pt = potential_targets(q, p);
            let key: Vec<Target> = node
                .map(|n| Target::new(Kind::StructureNode, n))
                .into_iter()
                .chain(pt.key.iter().copied())
                .collect();
            out.push(
                Finding::new(
                    &PE_ISLAND,
                    key.iter().copied().chain(pt.targets.iter().copied()),
                    format!("island{}", pt.suffix),
                    at.clone(),
                )
                .arg("form", "island")
                .arg("at", at)
                .arg("page", page)
                .arg("location", if node.is_some() { "node" } else { "main" })
                .arg("node", text.clone())
                .keyed_on(&key),
            );
        }
    }
    out
}

/// The connection point a PE island is named by, and its page: the first device CP of the potential in printed order
/// (`<tag>:<designation>`, natural order) that is drawn on a page.
fn first_point(q: &Q, partition: &ew_derive::Partition, p: PotentialId) -> Option<(String, String)> {
    let potential = partition.get(p)?;
    potential
        .cps
        .iter()
        .filter(|cp| potential.ips.binary_search(&cp.function).is_err())
        .filter_map(|cp| Some((cp_text(q, *cp), cp_page(q, cp.function, cp.idx)?)))
        .min_by(|(a, pa), (b, pb)| {
            natural_cmp(a, b)
                .then_with(|| a.cmp(b))
                .then_with(|| natural_cmp(pa, pb))
        })
}

// ---------------------------------------------------------------------------------------------------------
// EW-POT-026

/// EW-POT-026 "Earth carried on by a device" (doc 08 §3.7): safety, o r, warning, potential.
pub const EARTH_THROUGH_DEVICE: RuleMeta = RuleMeta {
    id: "EW-POT-026",
    message: key!("rule-ew-pot-026"),
    code: "005026",
    kind: RuleKind::Safety,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Potential,
    supersedes: &[],
};

/// EW-POT-026 (doc 08 §3.7): a clamp of a device with two protective wires or more, over which alone the earth reaches
/// another device, which loses it when this one is taken out. A terminal, a bar and an earth symbol may carry an earth
/// on ([`carries_earth`]). The earth of the potential comes from the incoming PE, an earth symbol or the rail of a bonded
/// terminal, else from its bars; without any of these nothing is judged here. One finding per clamp, targets the device
/// and those that would lose their earth.
#[derive(Clone, Copy, Debug)]
pub struct EarthThroughDevice;

/// The two points of each bridge at `cp`.
pub(super) fn bridges_at(q: &Q, cp: CpRef) -> Vec<(CpRef, CpRef)> {
    let at = q.idx().connections_at(cp.key());
    let bridges = at.filter_map(|c| {
        let c = q.connections().get(c)?;
        if !matches!(c.kind, ew_schema::ConnectionKind::Bridge(_)) {
            return None;
        }
        match (EndpointKey::of(&c.a), EndpointKey::of(&c.b)) {
            (Some(EndpointKey::Cp(f, a)), Some(EndpointKey::Cp(g, b))) => {
                Some((CpRef::new(f, a), CpRef::new(g, b)))
            }
            _ => None,
        }
    });
    bridges.collect()
}

/// The conductors of one PE potential, between its connection points.
struct EarthGraph {
    /// What each point is joined to: by a wire, by a bridge, on its device, or over the rail.
    joined: BTreeMap<CpRef, BTreeSet<CpRef>>,
    /// The points where the earth comes from.
    sources: BTreeSet<CpRef>,
    /// The points at the other ends of the wires at each clamp, one per wire.
    wires: BTreeMap<CpRef, Vec<CpRef>>,
}

impl EarthGraph {
    fn of(q: &Q, p: PotentialId) -> EarthGraph {
        let mut g = EarthGraph {
            joined: BTreeMap::new(),
            sources: BTreeSet::new(),
            wires: BTreeMap::new(),
        };
        let partition = q.get::<PotentialPartition>(());
        let Some(potential) = partition.get(p) else {
            return g;
        };
        let mut on_device: BTreeMap<Id<Device>, CpRef> = BTreeMap::new();
        for cp in &potential.cps {
            let function = q.functions().get(cp.function);
            if let Some(device) = function.and_then(|f| f.device) {
                let first = *on_device.entry(device).or_insert(*cp);
                g.join(first, *cp);
            }
            let def = function.and_then(|f| q.fndefs().get(f.def));
            if def.is_some_and(|d| ew_derive::layout::is_earth_point(&d.item.category)) {
                g.sources.insert(*cp);
            }
            for (a, b) in bridges_at(q, *cp) {
                g.join(a, b);
            }
        }
        for rail in q.get::<ew_derive::RailBondsQ>(()).by_location.values() {
            let mut on: Vec<CpRef> = rail.clone();
            on.retain(|cp| potential.cps.binary_search(cp).is_ok());
            g.sources.extend(on);
        }
        for w in &q.get::<PhysicalWiresOf>(p).wires {
            let [a, b] = w.ends;
            if w.bond.is_some() {
                continue;
            }
            g.join(a.cp, b.cp);
            for (at, to) in [(a, b), (b, a)] {
                match at.kind {
                    EndKind::Device => {
                        g.wires.entry(at.cp).or_default().push(to.cp);
                    }
                    EndKind::External => {
                        g.sources.insert(at.cp);
                    }
                    EndKind::Open => {}
                }
            }
        }
        if g.sources.is_empty() {
            let bars = potential.cps.iter().filter(|cp| is_earthing(q, cp.function));
            g.sources = bars.copied().collect();
        }
        g
    }

    fn join(&mut self, a: CpRef, b: CpRef) {
        self.joined.entry(a).or_default().insert(b);
        self.joined.entry(b).or_default().insert(a);
    }

    /// The points the earth reaches without `gone`.
    fn reached(&self, gone: &[CpRef]) -> BTreeSet<CpRef> {
        let mut out: BTreeSet<CpRef> = BTreeSet::new();
        let mut next: Vec<CpRef> = self.sources.iter().copied().collect();
        while let Some(cp) = next.pop() {
            if gone.contains(&cp) || !out.insert(cp) {
                continue;
            }
            next.extend(self.joined.get(&cp).into_iter().flatten());
        }
        out
    }
}

impl Rule for EarthThroughDevice {
    fn meta(&self) -> &'static RuleMeta {
        &EARTH_THROUGH_DEVICE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Potential(p) = *scope else {
            return Vec::new();
        };
        if final_type(q, p) != Some(PotentialType::Pe) {
            return Vec::new();
        }
        let device_of = |cp: &CpRef| q.functions().get(cp.function).and_then(|f| f.device);
        let g = EarthGraph::of(q, p);
        let mut out = Vec::new();
        for (clamp, others) in g.wires.iter().filter(|(_, others)| others.len() > 1) {
            let Some(device) = device_of(clamp).filter(|_| !carries_earth(q, clamp.function)) else {
                continue;
            };
            let (with, without) = (g.reached(&[]), g.reached(&[*clamp]));
            let mut lost: BTreeMap<Id<Device>, bool> = with
                .difference(&without)
                .filter_map(|cp| Some((device_of(cp)?, carries_earth(q, cp.function))))
                .filter(|(d, _)| *d != device)
                .collect();
            // The terminals between are named only where no device stands behind them.
            if lost.values().any(|holder| !holder) {
                lost.retain(|_, holder| !*holder);
            }
            if lost.is_empty() {
                continue;
            }
            let name = |d: Id<Device>| full_tag(q, d, ew_derive::text::record(Kind::Device));
            let mut losing: Vec<(Named, Id<Device>)> = lost.into_keys().map(|d| (name(d), d)).collect();
            losing.sort_by(|a, b| a.0.order(&b.0));
            // Where to join instead: a terminal or a bar that keeps its earth, the one wired to the clamp first.
            let holders = |cps: &mut dyn Iterator<Item = &CpRef>| -> Option<Named> {
                let kept = cps.filter(|cp| without.contains(cp) && carries_earth(q, cp.function));
                kept.filter_map(device_of).map(name).min_by(|a, b| a.order(b))
            };
            let join = holders(&mut others.iter()).or_else(|| holders(&mut without.iter()));
            let more = losing.len().saturating_sub(SHOWN_DEVICES);
            let shown = losing.iter().take(SHOWN_DEVICES).map(|(n, _)| n.clone());
            let tag = name(device);
            let mut finding = Finding::new(
                &EARTH_THROUGH_DEVICE,
                std::iter::once(device)
                    .chain(losing.iter().map(|(_, d)| *d))
                    .map(|d| Target::new(Kind::Device, d)),
                cp_label(q, *clamp),
                tag.clone(),
            )
            .arg("device", tag)
            .arg("clamp", cp_label(q, *clamp))
            .arg("lost", named(shown, more))
            .arg("more", counted(more))
            .arg("count", one_or_many(losing.len()))
            .arg("form", if join.is_some() { "named" } else { "none" });
            if let Some(join) = join {
                finding = finding.arg("join", join);
            }
            out.push(finding);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_pe_sizing_table_parses_and_is_unverified() {
        let t = pe_sizing();
        assert!(!t.verified, "NFR-COMP-05: nobody has checked the values yet");
        assert!(t.source.contains("IEC 60364-5-54"));
        assert_eq!(
            t.line_types,
            vec![
                PotentialType::L,
                PotentialType::L1,
                PotentialType::L2,
                PotentialType::L3
            ]
        );
        let d = |s: &str| s.parse::<Dec3>().unwrap();
        assert_eq!(t.required(d("1.5")), Some(d("1.5")));
        assert_eq!(t.required(d("16")), Some(d("16")));
        assert_eq!(t.required(d("25")), Some(d("16")));
        assert_eq!(t.required(d("35")), Some(d("16")));
        assert_eq!(t.required(d("50")), Some(d("25")));
        assert_eq!(t.required(d("120")), Some(d("60")));
    }

    #[test]
    fn a_sizing_table_without_an_open_last_row_is_refused() {
        let text = "verified = false\nsource = \"x\"\nline_types = [\"l\"]\n[[rows]]\nup_to_mm2 = \"16\"\npe = \"s\"\n";
        assert!(parse_pe_sizing(text).is_err());
        assert!(parse_pe_sizing("verified = true").is_err());
    }
}
