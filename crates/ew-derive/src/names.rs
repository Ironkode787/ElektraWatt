// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The names and own attributes of a potential, split out of the partition (ADR-0002 amendment 4: "a folio
//! renumber or a move re-derives names and not the topology"; ARCH §6.4 `potential_names`).
//!
//! - **`potential_name(p)`** (doc 08 §3.5): the name of the first definition in rank order ([`ranked_defs`]: natural
//!   order of the name, the defining point's printed text, the ID); else the first non-external source interruption point in page order (page position, anchor
//!   row, anchor column, ID); else the first external source interruption point in that order;
//!   else (step 2a) the printed address of the PLC channel the potential carries the signal of (`I0.3`);
//!   else (doc 08 §3.5 step 2b) the supply's name `<root>/<tag>:<designation>` when the
//!   potential is entered through the pass-through pair of a function f (its flow `upstream`): `<root>` is the
//!   name of the nearest upstream potential named by a definition or a source point (the walk passes potentials
//!   named by this step), `<tag>` f's displayed tag without its leading aspect sign and `<designation>` the
//!   pair's downstream CP (`L/S51:2`); else (step 2c) the first interruption point of any other direction in page
//!   order, non-external ones first (a target no source feeds, a supply coming in, still names the potential it
//!   carries); else `(<tag>:<designation>)` of the first member CP in (page position, row,
//!   column) order, ties by that name in natural order and then by CP ID. The aliases are every other distinct IP name on the potential,
//!   external points included, in natural order; points on a bond's `via` path (doc 03
//!   §9.6) are named on the bond, not on the potential. A signal takes the first IP name inside it, in page
//!   order.
//! - **`potential_attrs(p)`** (doc 03 §9.4): type, voltage, environment and class from the first definition in
//!   rank order ([`ranked_defs`]) that sets each; the conflict texts name definitions and CPs by their printed text,
//!   in printed order, never by ID; the type else from the member CPs' `potential_role`; roles that disagree are
//!   ranked by the fixed role order of `role_rank` (PE, PEN, FE, N, L1, L2, L3, L, L+, L−, M, signal,
//!   undefined), never by the CP order, which follows the random IDs of a new project.
//!   The voltage and the AC or DC else from what the first source output on the potential gives (doc 08 §14.6); two that
//!   give different voltages are a conflict.
//!   Nothing merges silently (doc 08 §3.6): every later definition whose value differs, and every member role
//!   that contradicts a defined type (FE on PE or PEN, PE or N on PEN are compatible, doc 08 §3.7), is a
//!   conflict, which EW-POT-001 reports with the potential's name. A rename does not reach the readers of the
//!   attributes (the wire properties, the flow).
//!
//! Both read one part of the partition ([`PartKey::Potential`]): an edit elsewhere does not reach them.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{natural_cmp, natural_key};
use ew_schema::{
    AcDc, Channel, ChannelKind, Endpoint, Function, IpDirection, PlcConfigProject, PotentialDef,
    PotentialEnv, PotentialType,
};
use ew_units::Dec3;

use crate::flow::FlowBfs;
use crate::ip::{IpFnInfo, IpInfoOf};
use crate::joins::designation_nth;
use crate::links::{BondPathsQ, FunctionLinksOf};
use crate::memo_keys::PartKey;
use crate::nets::{CpRef, NetId};
use crate::potentials::{
    Attr, AttrSource, NameSource, Potential, PotentialAttrs, PotentialId, PotentialName, PotentialPartition,
};
use crate::query::{Policy, Query};
use crate::supply::OutputVoltage;
use crate::{
    ChannelAddr, ChannelAddresses, ChannelsByCp, DeviceTag, DrawnPageOrder, FunctionCps, PageRef, Q,
    RepAnchorCell,
};

/// The value of [`PotentialNameOf`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PotentialNames {
    /// The canonical name: what the lists, the window and the checks call the potential.
    pub name: PotentialName,
    /// What is printed on a wire of the potential, its code under the numbering by potential and its marker under the
    /// marking by potential: the canonical name without step 2a, so that a PLC channel's address changes no wire
    /// number and no marker, and neither does a card addressed anew.
    pub on_wire: PotentialName,
    /// The aliases: the other distinct IP names, natural order.
    pub aliases: Vec<String>,
    /// Every distinct IP name on the potential (bond paths excluded), natural order.
    pub ip_names: Vec<String>,
    /// The name of each signal of the potential (ID order): the first IP name inside it in page order.
    pub signals: Vec<(NetId, Option<String>)>,
}

/// The words of a name the program computes from the connection point `cp` (steps 2b and 3 of the module text): the
/// point ([`cp_text`]) without its tag's sign, after the potential `root` it comes from (`24V/102S2:14`), else in
/// brackets (`(X3:2:1)`), so that it is never read as the point itself. The colon joins tag and pin, for no tag holds
/// one: with a sign that tags and pins hold themselves, two points could give one name. A pin that its function prints
/// more than once takes the `#n` of its label ([`cp_label`](crate::joins::cp_label)).
fn computed_name(q: &Q, root: Option<&str>, cp: CpRef) -> String {
    let point = cp_text(q, cp);
    let point = point.strip_prefix('-').unwrap_or(&point);
    let cps = q.get::<FunctionCps>(cp.function);
    let nth = (cps.iter().find(|c| c.idx == cp.idx))
        .and_then(|c| designation_nth(&cps, c.idx, &c.designation))
        .map(|n| format!("#{n}"))
        .unwrap_or_default();
    match root {
        Some(root) => format!("{root}/{point}{nth}"),
        None => format!("({point}{nth})"),
    }
}

/// The name of an unknown potential.
fn unknown() -> PotentialNames {
    let name = PotentialName {
        text: "?".to_owned(),
        source: NameSource::Fallback(CpRef::new(Id::from_uuid(Default::default()), 0)),
    };
    PotentialNames {
        on_wire: name.clone(),
        name,
        aliases: Vec::new(),
        ip_names: Vec::new(),
        signals: Vec::new(),
    }
}

/// The page-order key of an interruption point: (page position, anchor row, anchor column, ID).
fn ip_key(info: &IpFnInfo, f: Id<Function>) -> (usize, u32, u32, Id<Function>) {
    (info.order.0, info.order.1, info.order.2, f)
}

/// `potential_name(p)`: see the module documentation. Policy Memo.
#[derive(Debug)]
pub struct PotentialNameOf;

impl Query for PotentialNameOf {
    type Key = PotentialId;
    type Value = PotentialNames;
    const FAMILY: &'static str = "potential_name";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PotentialId) -> Arc<PotentialNames> {
        let partition = q.get_part::<PotentialPartition>((), PartKey::Potential(*key));
        let Some(comp) = partition.component_of(*key) else {
            return Arc::new(unknown());
        };
        let Some(p) = &comp.potential else {
            return Arc::new(unknown());
        };
        let on_path = q.get_value_part::<BondPathsQ>(());
        let on_path = &on_path.on_path;
        let infos: Vec<(Id<Function>, Arc<IpFnInfo>)> =
            p.ips.iter().map(|f| (*f, q.get::<IpInfoOf>(*f))).collect();
        let info = |f: Id<Function>| infos.iter().find(|(g, _)| *g == f).map(|(_, i)| i);

        let mut ip_names: Vec<String> = infos
            .iter()
            .filter(|(f, _)| !on_path.contains(f))
            .map(|(_, i)| i.name().to_owned())
            .collect();
        ip_names.sort_by(|a, b| natural_cmp(a, b).then_with(|| a.cmp(b)));
        ip_names.dedup();

        let def_rows = ranked_defs(q, p);
        let on_wire = if let Some((d0, first)) = def_rows.first() {
            PotentialName {
                text: first.name.as_str().to_owned(),
                source: NameSource::Def(*d0),
            }
        } else if let Some((f, i)) = [false, true].into_iter().find_map(|external| {
            // Non-external source points name first; external ones only when none does.
            infos
                .iter()
                .filter(|(f, i)| {
                    i.spec.as_ref().is_some_and(|s| {
                        s.direction == IpDirection::Source && s.external.is_some() == external
                    }) && !on_path.contains(f)
                })
                .min_by_key(|(f, i)| ip_key(i, *f))
        }) {
            PotentialName {
                text: i.name().to_owned(),
                source: NameSource::SourceIp(*f),
            }
        } else if let Some(supply) = supply_name(q, *key) {
            supply
        } else if let Some((f, i)) = [false, true].into_iter().find_map(|external| {
            // Step 2c: a point no source feeds (a target placed first, a supply coming in from elsewhere) still names
            // the potential it carries; non-external points first, as in step 2.
            infos
                .iter()
                .filter(|(f, i)| {
                    i.spec.as_ref().is_some_and(|s| s.external.is_some() == external) && !on_path.contains(f)
                })
                .min_by_key(|(f, i)| ip_key(i, *f))
        }) {
            PotentialName {
                text: i.name().to_owned(),
                source: NameSource::SourceIp(*f),
            }
        } else {
            fallback_name(q, p)
        };
        let address = match on_wire.source {
            NameSource::Def(_) => None,
            _ => channel_name(q, p, &ip_names),
        };
        let name = address.unwrap_or_else(|| on_wire.clone());
        let aliases: Vec<String> = ip_names.iter().filter(|n| **n != name.text).cloned().collect();
        let signals: Vec<(NetId, Option<String>)> = comp
            .signals
            .iter()
            .map(|s| {
                let first = s
                    .ips
                    .iter()
                    .filter_map(|f| info(*f).map(|i| (ip_key(i, *f), i)))
                    .min_by_key(|(k, _)| *k)
                    .map(|(_, i)| i.name().to_owned());
                (s.id, first)
            })
            .collect();
        Arc::new(PotentialNames {
            name,
            on_wire,
            aliases,
            ip_names,
            signals,
        })
    }
}

/// Step 2a of doc 08 §3.5: the printed address (`I0.3`) of the PLC channel bound to a member CP, the first in natural
/// order where several are; with more than one PLC configuration project, whose addresses may be alike, after the tag
/// of the channel's module (`102A2/I0.3`). `None` where an interruption point names the potential, where no channel
/// with an address is on it, and where it is a supply that an input only watches: its own pins give it a supply's or an
/// earth's type, or a protective device is on it.
fn channel_name(q: &Q, p: &Potential, ip_names: &[String]) -> Option<PotentialName> {
    if !ip_names.is_empty() {
        return None;
    }
    let bound = q.get::<ChannelsByCp>(());
    let several = q.table::<PlcConfigProject>().len() > 1;
    let (text, channel) = (p.cps.iter())
        .flat_map(|cp| bound.at_cp(cp.function, cp.idx))
        .filter_map(|id| {
            let module = q.table::<Channel>().get(id)?.module;
            let addresses = q.get::<ChannelAddresses>(module);
            let ChannelAddr::At { text, .. } = &addresses.iter().find(|a| a.channel == id)?.address else {
                return None;
            };
            let tag = several.then(|| crate::short_tag(q, module));
            Some((
                tag.map_or_else(
                    || text.clone(),
                    |t| format!("{}/{text}", t.strip_prefix('-').unwrap_or(&t)),
                ),
                id,
            ))
        })
        .min_by(|(a, x), (b, y)| natural_cmp(a, b).then_with(|| a.cmp(b)).then_with(|| x.cmp(y)))?;
    let own = q.get::<PotentialAttrsOf>(p.id);
    let supply = (own.ptype.as_ref())
        .is_some_and(|t| !matches!(t.value, PotentialType::Signal | PotentialType::Undefined));
    let output = (q.table::<Channel>().get(channel))
        .is_some_and(|c| matches!(c.kind, ChannelKind::Do | ChannelKind::Ao));
    let fused = || (p.cps.iter()).any(|cp| q.get::<FunctionLinksOf>(cp.function).protection);
    (!supply && (output || !fused())).then_some(PotentialName {
        text,
        source: NameSource::Channel(channel),
    })
}

/// Step 2b of doc 08 §3.5: `<root>/<tag without aspect sign>:<designation>` ([`computed_name`]) of the pass-through
/// pair that enters `key` from upstream (its flow entry's `upstream`), the designation the pair's CP on this side.
/// `<root>` is the name of the nearest upstream potential named by a definition or a source point; potentials
/// named by this step, those a channel's address names among them, are walked through. `None` (step 3 applies) when the potential has no upstream, when the
/// walk reaches a potential named by the fallback or a revisit (the flow is a tree; the guard ends a walk that
/// would not be one).
fn supply_name(q: &Q, key: PotentialId) -> Option<PotentialName> {
    let entry = |p: PotentialId| {
        q.get_part::<FlowBfs>((), PartKey::Flow(p))
            .entries
            .get(&p)
            .and_then(|e| e.upstream)
    };
    let up = entry(key)?;
    let mut seen: BTreeSet<PotentialId> = BTreeSet::from([key]);
    let mut at = up.from;
    let root = loop {
        if !seen.insert(at) {
            return None;
        }
        let names = q.get::<PotentialNameOf>(at);
        match names.on_wire.source {
            NameSource::Def(_) | NameSource::SourceIp(_) => break names.on_wire.text.clone(),
            NameSource::Supply { .. } => at = entry(at)?.from,
            NameSource::Fallback(_) | NameSource::Channel(_) => return None,
        }
    };
    Some(PotentialName {
        text: computed_name(q, Some(&root), CpRef::new(up.function, up.to_idx)),
        source: NameSource::Supply { via: up.function },
    })
}

/// A definition and its record, as [`ranked_defs`] lists them.
pub type RankedDef = (Id<PotentialDef>, Arc<PotentialDef>);

/// The definitions of a potential in their rank (doc 08 §3.6): natural order of the
/// name, then the defining point's printed text (`<tag>:<designation>` of its CP, a junction's after every CP's), then
/// the ID. The first applies its values and names the potential; the ID decides only between two definitions that
/// print alike, so the applied values and the texts do not follow the random IDs of a new project. A potential with
/// one definition reads nothing else.
pub fn ranked_defs(q: &Q, p: &Potential) -> Vec<RankedDef> {
    let mut rows: Vec<RankedDef> = p
        .defs
        .iter()
        .filter_map(|d| q.potential_defs().get(*d).map(|r| (*d, Arc::clone(r))))
        .collect();
    if rows.len() < 2 {
        return rows;
    }
    let mut keyed: Vec<(Option<String>, RankedDef)> = rows
        .drain(..)
        .map(|(d, r)| (def_point_text(q, &r), (d, r)))
        .collect();
    keyed.sort_by(|(ta, (da, ra)), (tb, (db, rb))| {
        natural_cmp(ra.name.as_str(), rb.name.as_str())
            .then_with(|| ra.name.as_str().cmp(rb.name.as_str()))
            .then_with(|| match (ta, tb) {
                (Some(a), Some(b)) => natural_cmp(a, b).then_with(|| a.cmp(b)),
                (a, b) => a.is_none().cmp(&b.is_none()),
            })
            .then_with(|| da.cmp(db))
    });
    keyed.into_iter().map(|(_, row)| row).collect()
}

/// The printed text of a definition's point: `<tag>:<designation>` of its CP; `None` for a junction or a point of a
/// newer format.
fn def_point_text(q: &Q, def: &PotentialDef) -> Option<String> {
    match def.at {
        Endpoint::Cp(f, idx) => Some(cp_text(q, CpRef::new(f, idx))),
        _ => None,
    }
}

/// A definition as a message prints it: `definition <name> at <tag>:<designation>` (`definition <name>` at a junction),
/// never its ID.
pub fn def_text(q: &Q, def: &PotentialDef) -> String {
    match def_point_text(q, def) {
        Some(at) => format!("definition {} at {at}", def.name.as_str()),
        None => format!("definition {}", def.name.as_str()),
    }
}

/// `<tag>:<designation>` of a CP: its function's device tag as a report prints it (`?` without one) and the CP's
/// designation (its index without one); the designation alone for a device that has no tag (an earth connection).
pub fn cp_text(q: &Q, cp: CpRef) -> String {
    let tag = q
        .functions()
        .get(cp.function)
        .and_then(|f| f.device)
        .and_then(|d| q.get::<DeviceTag>(d).as_ref().as_ref().map(|t| t.short()))
        .unwrap_or_else(|| "?".to_owned());
    let designation = q
        .get::<FunctionCps>(cp.function)
        .iter()
        .find(|c| c.idx == cp.idx)
        .map_or_else(|| cp.idx.to_string(), |c| c.designation.clone());
    if tag.is_empty() {
        return designation;
    }
    format!("{tag}:{designation}")
}

/// The fallback name `(<tag without aspect sign>:<designation>)` ([`computed_name`]) of the first member CP (not an IP) in (page position, row, column) order
/// of its function's first representation; ties go to the name in natural order (then bytes) and only then to the CP
/// ID, so two CPs of one anchor cell (a terminal's two sides) name the potential alike in every fresh copy of a
/// project (an ID of a new project is random).
fn fallback_name(q: &Q, p: &Potential) -> PotentialName {
    let is_ip = |f: Id<Function>| p.ips.binary_search(&f).is_ok();
    let order = q.get::<DrawnPageOrder>(());
    let reps = q.reps();
    let key = |cp: &CpRef| {
        let rep = q.idx().reps_of_function(cp.function).next();
        let pos = rep
            .and_then(|r| reps.get(r))
            .and_then(|r| order.position(PageRef::Drawn(r.page)))
            .unwrap_or(usize::MAX);
        let cell = rep.and_then(|r| q.get::<RepAnchorCell>(r).as_ref().clone());
        let (row, col) = cell.map_or((u32::MAX, u32::MAX), |c| (c.row, c.column));
        (pos, row, col)
    };
    let keyed: Vec<_> = p
        .cps
        .iter()
        .filter(|cp| !is_ip(cp.function))
        .map(|cp| (key(cp), *cp))
        .collect();
    // Only the CPs that tie on the first key are named, so the family reads no other member's tag.
    let first = keyed
        .iter()
        .map(|(k, _)| *k)
        .min()
        .map_or_else(
            || p.cps.first().copied().into_iter().collect(),
            |min| {
                keyed
                    .iter()
                    .filter(|(k, _)| *k == min)
                    .map(|(_, cp)| *cp)
                    .collect::<Vec<_>>()
            },
        )
        .into_iter()
        .map(|cp| (computed_name(q, None, cp), cp))
        .min_by(|(ta, a), (tb, b)| {
            natural_cmp(ta, tb)
                .then_with(|| ta.cmp(tb))
                .then_with(|| a.id().cmp(&b.id()))
        });
    let Some((text, cp)) = first else {
        return unknown().name;
    };
    // A protective earth that only an earth symbol (a device without a tag) names is PE, not that symbol's pin (`1`,
    // an imported earth point's).
    let tagless = q
        .functions()
        .get(cp.function)
        .and_then(|f| f.device)
        .and_then(|d| q.get::<DeviceTag>(d).as_ref().as_ref().map(|t| t.short()))
        .is_some_and(|t| t.is_empty());
    let earth = tagless
        && q.get::<PotentialAttrsOf>(p.id)
            .attrs
            .ptype
            .as_ref()
            .is_some_and(|t| t.value == PotentialType::Pe);
    PotentialName {
        text: if earth { "PE".to_owned() } else { text },
        source: NameSource::Fallback(cp),
    }
}

/// The attribute two definitions of one potential disagree on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DefAttr {
    /// The type.
    Type,
    /// The voltage.
    Voltage,
    /// The environment (AC or DC, frequency, earthing).
    Environment,
    /// The circuit class.
    Class,
}

/// One EW-POT-001 conflict of a potential's own attributes (doc 08 §3.6), by the records it is about, never by
/// text: the check words it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AttrConflict {
    /// Two definitions set `attr` differently: `def`'s value loses to `applied`'s, the first in rank order that
    /// sets it.
    Defs {
        /// The attribute.
        attr: DefAttr,
        /// The definition whose value does not apply.
        def: Id<PotentialDef>,
        /// The definition whose value applies.
        applied: Id<PotentialDef>,
    },
    /// A member CP whose role contradicts the type the definition `def` gives.
    Role {
        /// The CP.
        cp: CpRef,
        /// Its role.
        role: PotentialType,
        /// The definition that gives the type.
        def: Id<PotentialDef>,
    },
    /// Member CPs of two roles meet on a potential that no definition types: `cp` (the first in printed order of the
    /// role `role`) against `first` (the first of the role that applies, `applied`).
    Roles {
        /// The first member CP of the role that applies.
        first: CpRef,
        /// The role that applies (the type).
        applied: PotentialType,
        /// The first member CP of the other role.
        cp: CpRef,
        /// The other role.
        role: PotentialType,
    },
    /// Two outputs of sources whose voltages do not meet (doc 08 §14.13): `cp` against `first`, whose voltage the
    /// potential has.
    Outputs {
        /// The first output in printed order, with what it gives.
        first: (CpRef, OutputVoltage),
        /// The other output, with what it gives.
        cp: (CpRef, OutputVoltage),
    },
    /// An output whose voltage does not meet the one the definition `def` says of what comes in (doc 08 §14.13).
    Defined {
        /// The definition, whose value the potential has.
        def: Id<PotentialDef>,
        /// The output, with what it gives.
        cp: (CpRef, OutputVoltage),
    },
}

impl AttrConflict {
    /// The conflict in English (the check words it for a person).
    pub fn detail(&self, q: &Q) -> String {
        let defs = q.potential_defs();
        match self {
            AttrConflict::Defs { attr, def, applied } => {
                let (Some(d), Some(a)) = (defs.get(*def), defs.get(*applied)) else {
                    return "two definitions disagree".to_owned();
                };
                let (what, value, applies) = match attr {
                    DefAttr::Type => ("type", format!("{:?}", d.ptype), format!("{:?}", a.ptype)),
                    DefAttr::Voltage => {
                        let v = |x: &PotentialDef| x.voltage.map(|v| format!("{v} V")).unwrap_or_default();
                        ("voltage", v(d), v(a))
                    }
                    DefAttr::Environment => ("environment", format!("{:?}", d.env), format!("{:?}", a.env)),
                    DefAttr::Class => (
                        "circuit class",
                        format!("{:?}", d.circuit_class),
                        format!("{:?}", a.circuit_class),
                    ),
                };
                format!(
                    "{} sets {what} {value}; {applies} applies (first definition in natural order)",
                    def_text(q, d)
                )
            }
            AttrConflict::Role { cp, role, def } => format!(
                "member CP {} has role {role:?}; the defined type {:?} applies",
                cp_text(q, *cp),
                defs.get(*def).and_then(|d| d.ptype.clone())
            ),
            AttrConflict::Roles { applied, role, .. } => {
                format!("member roles {role:?} meet {applied:?}; the first in role order applies")
            }
            AttrConflict::Outputs { first, cp } => format!(
                "output {} gives {} V; {} V of {} applies",
                cp_text(q, cp.0),
                cp.1.voltage,
                first.1.voltage,
                cp_text(q, first.0)
            ),
            AttrConflict::Defined { def, cp } => format!(
                "output {} gives {} V; the definition {} applies",
                cp_text(q, cp.0),
                cp.1.voltage,
                defs.get(*def).map(|d| def_text(q, d)).unwrap_or_default()
            ),
        }
    }
}

/// The value of [`PotentialAttrsOf`]: the own attributes and their conflicts.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PotentialAttrsV {
    /// The attributes.
    pub attrs: PotentialAttrs,
    /// What a definition or an output states of its voltage, for [`voltages_meet`].
    pub stated: VoltageSide,
    /// The EW-POT-001 conflicts, in the order found: the definitions' type, the member CPs' roles in printed order,
    /// then the definitions' voltage and their environment in rank order, the outputs in printed order, and the
    /// definitions' class in rank order.
    pub conflicts: Vec<AttrConflict>,
}

impl std::ops::Deref for PotentialAttrsV {
    type Target = PotentialAttrs;
    fn deref(&self) -> &PotentialAttrs {
        &self.attrs
    }
}

/// `potential_attrs(p)`: see the module documentation. Policy Memo.
#[derive(Debug)]
pub struct PotentialAttrsOf;

impl Query for PotentialAttrsOf {
    type Key = PotentialId;
    type Value = PotentialAttrsV;
    const FAMILY: &'static str = "potential_attrs";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PotentialId) -> Arc<PotentialAttrsV> {
        let partition = q.get_part::<PotentialPartition>((), PartKey::Potential(*key));
        let Some(p) = partition.get(*key) else {
            return Arc::new(PotentialAttrsV::default());
        };
        Arc::new(attrs_of(q, p))
    }
}

/// The first definition in rank order that sets an attribute (`get`), as an [`Attr`]; every later definition whose
/// value differs is a conflict of `attr`.
fn def_attr<T: Clone + PartialEq>(
    def_rows: &[RankedDef],
    attr: DefAttr,
    conflicts: &mut Vec<AttrConflict>,
    get: impl Fn(&PotentialDef) -> Option<T>,
) -> Option<Attr<T>> {
    let (applied, value) = def_rows.iter().find_map(|(d, r)| get(r).map(|v| (*d, v)))?;
    for (d, r) in def_rows {
        if get(r).is_some_and(|other| other != value) {
            conflicts.push(AttrConflict::Defs {
                attr,
                def: *d,
                applied,
            });
        }
    }
    Some(Attr {
        value,
        source: AttrSource::Def(applied),
    })
}

fn attrs_of(q: &Q, p: &Potential) -> PotentialAttrsV {
    let mut conflicts: Vec<AttrConflict> = Vec::new();
    let def_rows = ranked_defs(q, p);
    let ptype = def_attr(&def_rows, DefAttr::Type, &mut conflicts, |r| r.ptype.clone());
    if let Some(t) = &ptype
        && let AttrSource::Def(def) = t.source
    {
        let mut contradicting: Vec<(String, CpRef, PotentialType)> = member_roles(q, p)
            .into_iter()
            .filter(|(_, role)| !role_compatible(&t.value, role))
            .map(|(cp, role)| (cp_text(q, cp), cp, role))
            .collect();
        // The printed order, never the CP (ID) order; two CPs that print alike with one role are one conflict.
        contradicting.sort_by(|(a, ca, ra), (b, cb, rb)| {
            natural_cmp(a, b)
                .then_with(|| a.cmp(b))
                .then_with(|| format!("{ra:?}").cmp(&format!("{rb:?}")))
                .then_with(|| ca.cmp(cb))
        });
        contradicting.dedup_by(|(a, _, ra), (b, _, rb)| a == b && ra == rb);
        for (_, cp, role) in contradicting {
            conflicts.push(AttrConflict::Role { cp, role, def });
        }
    }
    let ptype = ptype.or_else(|| role_type(q, p, &mut conflicts));
    let (voltage, env, stated) = voltage_of(q, p, &def_rows, ptype.as_ref(), &mut conflicts);
    let circuit_class = def_attr(&def_rows, DefAttr::Class, &mut conflicts, |r| {
        r.circuit_class.clone()
    });
    PotentialAttrsV {
        attrs: PotentialAttrs {
            ptype,
            voltage,
            env,
            circuit_class,
        },
        stated,
        conflicts,
    }
}

/// Who states a voltage on a potential.
enum StatedBy {
    Def(RankedDef),
    Output(CpRef, OutputVoltage),
}

/// The voltage and the environment of the potential `p`, and what is stated of them (doc 08 §14.6 rule 1): each by the
/// first definition that sets it, else by the first output in printed order that is no return, else by the first return
/// ([`crate::supply::output_at`]). Every other definition and output is held against those by [`voltages_meet`]; the
/// frequency and the earthing of two definitions must be the same.
fn voltage_of(
    q: &Q,
    p: &Potential,
    def_rows: &[RankedDef],
    ptype: Option<&Attr<PotentialType>>,
    conflicts: &mut Vec<AttrConflict>,
) -> (Option<Attr<Dec3>>, Option<Attr<PotentialEnv>>, VoltageSide) {
    let potential_type = ptype.map(|t| t.value.clone());
    let mut outputs: Vec<(CpRef, OutputVoltage)> = crate::supply::source_outputs(q, p)
        .into_iter()
        .filter_map(|cp| Some((cp, crate::supply::output_at(q, cp)?)))
        .collect();
    // The pin's text reads its device's tag: only where there is more than one is it asked for.
    if outputs.len() > 1 {
        outputs.sort_by_cached_key(|(cp, o)| (o.returns, natural_key(&cp_text(q, *cp)), *cp));
    }
    let defined = def_rows.iter().cloned().map(StatedBy::Def);
    let stated: Vec<(StatedBy, VoltageSide)> = defined
        .chain(outputs.into_iter().map(|(cp, o)| StatedBy::Output(cp, o)))
        .map(|by| {
            let (own_type, side) = match &by {
                StatedBy::Def((_, d)) => (
                    d.ptype.clone(),
                    VoltageSide {
                        voltage: d.voltage,
                        ac_dc: d.env.ac_dc.clone(),
                        ..VoltageSide::default()
                    },
                ),
                StatedBy::Output(cp, o) => (crate::supply::role_at(q, *cp), VoltageSide::of_output(o)),
            };
            let ptype = own_type.or_else(|| potential_type.clone());
            (by, VoltageSide { ptype, ..side })
        })
        .collect();
    let env_of = |by: &StatedBy| match by {
        StatedBy::Def((_, d)) => (!d.env.is_empty()).then(|| d.env.clone()),
        StatedBy::Output(_, o) => Some(PotentialEnv {
            ac_dc: o.ac_dc.clone(),
            ..PotentialEnv::default()
        }),
    };
    let source = |by: &StatedBy| match by {
        StatedBy::Def((d, _)) => AttrSource::Def(*d),
        StatedBy::Output(_, o) => o.source,
    };
    // What applies, each with its place in `stated`.
    let voltage = (stated.iter().enumerate()).find_map(|(i, (by, side))| {
        Some((
            i,
            Attr {
                value: side.voltage?,
                source: source(by),
            },
        ))
    });
    let env = (stated.iter().enumerate()).find_map(|(i, (by, _))| {
        Some((
            i,
            Attr {
                value: env_of(by)?,
                source: source(by),
            },
        ))
    });
    let applied = [voltage.as_ref().map(|v| v.0), env.as_ref().map(|e| e.0)];
    let apart = |i: usize| {
        let before = applied.iter().flatten().copied().filter(|a| *a < i);
        before
            .into_iter()
            .find(|a| !voltages_meet(&stated[*a].1, &stated[i].1))
    };
    let mut environment: Vec<AttrConflict> = Vec::new();
    let mut of_outputs: Vec<AttrConflict> = Vec::new();
    for (i, (by, side)) in stated.iter().enumerate() {
        let apart = apart(i).map(|a| &stated[a]);
        match (by, apart) {
            (StatedBy::Output(cp, o), Some((StatedBy::Def((def, _)), _))) => {
                of_outputs.push(AttrConflict::Defined {
                    def: *def,
                    cp: (*cp, o.clone()),
                });
            }
            (StatedBy::Output(cp, o), Some((StatedBy::Output(first, given), _))) => {
                of_outputs.push(AttrConflict::Outputs {
                    first: (*first, given.clone()),
                    cp: (*cp, o.clone()),
                });
            }
            (StatedBy::Def((def, d)), apart) => {
                let mut differs = None;
                if let Some((StatedBy::Def((a, _)), there)) = apart {
                    // Where one of the two says AC or DC alone, that is what stands apart.
                    if side.voltage.is_some() && there.voltage.is_some() {
                        conflicts.push(AttrConflict::Defs {
                            attr: DefAttr::Voltage,
                            def: *def,
                            applied: *a,
                        });
                    } else {
                        differs = Some(*a);
                    }
                }
                let rest = |env: &PotentialEnv| PotentialEnv {
                    ac_dc: None,
                    ..env.clone()
                };
                if let Some(Attr {
                    value,
                    source: AttrSource::Def(a),
                }) = env.as_ref().map(|e| &e.1)
                    && !d.env.is_empty()
                    && rest(&d.env) != rest(value)
                {
                    differs = differs.or(Some(*a));
                }
                if let Some(applied) = differs {
                    environment.push(AttrConflict::Defs {
                        attr: DefAttr::Environment,
                        def: *def,
                        applied,
                    });
                }
            }
            (StatedBy::Output(..), None) => {}
        }
    }
    conflicts.append(&mut environment);
    conflicts.append(&mut of_outputs);
    let (voltage, by) = voltage.map_or((None, None), |(i, v)| (Some(v), Some(&stated[i].1)));
    let env = env.map(|(_, e)| e).filter(|e| !e.value.is_empty());
    let side = VoltageSide {
        ptype: potential_type,
        voltage: voltage.as_ref().map(|v| v.value),
        ac_dc: env.as_ref().and_then(|e| e.value.ac_dc.clone()),
        returns: by.is_some_and(|s| s.returns),
    };
    (voltage, env, side)
}

/// The roles of the member CPs that are not interruption points and declare one, in CP order.
pub(crate) fn member_roles(q: &Q, p: &Potential) -> Vec<(CpRef, PotentialType)> {
    p.cps
        .iter()
        .filter(|cp| p.ips.binary_search(&cp.function).is_err())
        .filter_map(|cp| {
            let fcps = q.get::<FunctionCps>(cp.function);
            fcps.iter()
                .find(|c| c.idx == cp.idx)
                .and_then(|c| c.potential_role.clone())
                .map(|role| (*cp, role))
        })
        .collect()
}

/// Whether a member CP `role` may meet the type `defined` (a definition's, or the member role of a lower
/// [`role_rank`]) on one potential, or on the two sides of a pass-through ([`crate::FlowBfs`]), which a closed contact
/// makes one (doc 08 §3.6, the pairs of EW-POT-001). Either order of the two:
///
/// - **Nothing to report:** equal values; an FE role on a PE or PEN potential (a separate check, EW-POT-003); PE or N
///   on PEN; L on one phase, L1, L2 or L3 (a single-phase input fed from one phase); M with L− (two names
///   of one 0 V); a signal on any conductor but an earth (a signal pin wired straight to a supply is a fixed level);
///   an undefined role, or one of a newer format, with anything (it says nothing).
/// - **A fault:** every other pair: a live conductor (L1, L2, L3, L, L+) on PE, PEN, FE, N, 0 V or another live
///   conductor; N on PE or FE (N and PE meet only in a PEN conductor); AC with DC; a signal on an earth.
/// - **A bond:** 0 V (M or L−) on PE. A wire drawn straight from a 0 V point to a protective-earth point is the
///   bond itself and never joins the two (`EarthWire`, the drawn bond); 0 V and PE that still meet here are joined
///   some other way, and the bond is declared on the wire that joins them (Draw ▸ Connect ▸ Bond).
pub fn role_compatible(defined: &PotentialType, role: &PotentialType) -> bool {
    use PotentialType::{Fe, L, L1, L2, L3, LMinus, M, N, Pe, Pen, Signal, Undefined, Unknown};
    let pair = |a: &PotentialType, b: &PotentialType| {
        matches!(
            (a, b),
            (Pe | Pen, Fe) | (Pen, Pe | N) | (L1 | L2 | L3, L) | (M, LMinus) | (Undefined | Unknown(_), _)
        ) || (*a == Signal && !matches!(b, Pe | Pen | Fe))
    };
    defined == role || pair(defined, role) || pair(role, defined)
}

/// One side of a point where two voltages meet: what a definition, an output or a conductor that comes in states; each
/// member empty where it says nothing.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct VoltageSide {
    /// Its type; of a side without one of its own, its potential's.
    pub ptype: Option<PotentialType>,
    /// Its voltage in V.
    pub voltage: Option<Dec3>,
    /// AC or DC.
    pub ac_dc: Option<AcDc>,
    /// Whether it is the return of a source, whatever its type.
    pub returns: bool,
}

impl VoltageSide {
    /// What the output `o` states, without a type.
    pub fn of_output(o: &OutputVoltage) -> VoltageSide {
        VoltageSide {
            ptype: None,
            voltage: Some(o.voltage),
            ac_dc: o.ac_dc.clone(),
            returns: o.returns,
        }
    }
}

/// Whether the voltages of `a` and `b` may meet, on one potential or across one device that passes it on (doc 08
/// §14.13), whichever is drawn last; [`role_compatible`] answers for their types. A return meets every voltage; AC does
/// not meet DC; what a side leaves open is not compared; and a phase (L1, L2, L3) meets the voltage √3 below its own, as
/// one system is stated between the phases or to N.
pub fn voltages_meet(a: &VoltageSide, b: &VoltageSide) -> bool {
    use PotentialType::{L1, L2, L3};
    let returns = |s: &VoltageSide| s.returns || s.ptype.as_ref().is_some_and(crate::supply::is_return);
    if returns(a) || returns(b) {
        return true;
    }
    if crate::supply::currents_differ(a.ac_dc.as_ref(), b.ac_dc.as_ref()) {
        return false;
    }
    let Some((va, vb)) = a.voltage.zip(b.voltage) else {
        return true;
    };
    let (higher, high, low) = if va > vb { (a, va, vb) } else { (b, vb, va) };
    high == low || (matches!(higher.ptype, Some(L1 | L2 | L3)) && is_near(high, low, 1))
}

/// Whether `volts` is `other` times √3 to the power `root3` (−1, 0, 1), within 5 %.
pub fn is_near(volts: Dec3, other: Dec3, root3: i32) -> bool {
    let (up, down) = match root3 {
        0 => (1_000, 1_000),
        r if r > 0 => (1_732, 1_000),
        _ => (1_000, 1_732),
    };
    let (a, b) = (i128::from(volts.0) * down, i128::from(other.0) * up);
    (a - b).abs() * 20 <= b
}

/// The rank of a member CP role when the roles of a potential disagree (the lowest applies): the protective
/// roles first, then the neutral, the phases, DC, signal and undefined, a role of a newer format last. The
/// order is fixed so that the applied type and the conflict text never follow the CP order, which is the ID
/// order and so random in a new project (the blind replay `gpp-2` differed on it).
fn role_rank(role: &PotentialType) -> u8 {
    use PotentialType::{Fe, L, L1, L2, L3, LMinus, LPlus, M, N, Pe, Pen, Signal, Undefined, Unknown};
    match role {
        Pe => 0,
        Pen => 1,
        Fe => 2,
        N => 3,
        L1 => 4,
        L2 => 5,
        L3 => 6,
        L => 7,
        LPlus => 8,
        LMinus => 9,
        M => 10,
        Signal => 11,
        Undefined => 12,
        Unknown(_) => 13,
    }
}

/// The type from member CP roles: the first role in [`role_rank`] order (two newer-format roles by their
/// text); every other distinct role that is not [`role_compatible`] with it is a conflict, named by its first member
/// CP in printed order against the first of the applied role. The source is the first member CP with that role.
fn role_type(q: &Q, p: &Potential, conflicts: &mut Vec<AttrConflict>) -> Option<Attr<PotentialType>> {
    let roles = member_roles(q, p);
    let key = |r: &PotentialType| (role_rank(r), format!("{r:?}"));
    let (cp, applied) = roles
        .iter()
        .min_by(|(a_cp, a), (b_cp, b)| key(a).cmp(&key(b)).then_with(|| a_cp.cmp(b_cp)))
        .cloned()?;
    // The first member CP of a role in printed order, never the CP (ID) order.
    let first_of = |role: &PotentialType| {
        roles
            .iter()
            .filter(|(_, r)| r == role)
            .map(|(c, _)| (cp_text(q, *c), *c))
            .min_by(|(a, ca), (b, cb)| natural_cmp(a, b).then_with(|| a.cmp(b)).then_with(|| ca.cmp(cb)))
            .map(|(_, c)| c)
    };
    let mut others: Vec<&PotentialType> = roles
        .iter()
        .map(|(_, r)| r)
        .filter(|r| !role_compatible(&applied, r))
        .collect();
    others.sort_by_key(|r| key(r));
    others.dedup();
    let first = first_of(&applied).unwrap_or(cp);
    for role in others {
        if let Some(c) = first_of(role) {
            conflicts.push(AttrConflict::Roles {
                first,
                applied: applied.clone(),
                cp: c,
                role: role.clone(),
            });
        }
    }
    Some(Attr {
        value: applied,
        source: AttrSource::Role(cp),
    })
}

/// The potential named `name` (its canonical name), the first in ID order. Reads `potential_name` of every
/// potential until it finds it.
pub fn potential_named(q: &Q, name: &str) -> Option<PotentialId> {
    let partition = q.get::<PotentialPartition>(());
    partition
        .potentials()
        .map(|p| p.id)
        .find(|id| q.get::<PotentialNameOf>(*id).name.text == name)
}

/// The type of potential `id`: its own (a definition's or a member's role), else the type its name says when a
/// definition, a source point or the supply gives the name and the name is a conductor's
/// ([`crate::conductor_of_name`]).
pub fn said_type(q: &Q, id: PotentialId) -> Option<PotentialType> {
    if let Some(t) = q.get::<PotentialAttrsOf>(id).ptype.as_ref() {
        return Some(t.value.clone());
    }
    let name = q.get::<PotentialNameOf>(id).name.clone();
    if matches!(name.source, NameSource::Fallback(_)) {
        return None;
    }
    crate::conductor_of_name(&name.text).map(|(t, _)| t)
}
