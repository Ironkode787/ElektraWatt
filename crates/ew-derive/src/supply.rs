// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What feeds a potential, and the devices no supply reaches (doc 08 §14.4, §14.5): the facts the window, the check and
//! a wire's Properties say in words. The flow itself is `flow.rs`; the terminals a missing supply comes in at are the
//! session's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::natural_cmp;
use ew_model::EndpointKey;
use ew_schema::{AcDc, ConnectionKind, Device, Function, FunctionKind, PotentialType, TechVal, Unit};
use ew_units::Dec3;

use crate::flow::{FlowBfs, PotentialFlow};
use crate::links::FunctionLinksOf;
use crate::nets::CpRef;
use crate::potentials::{PotentialId, PotentialPartition, potential_part};
use crate::query::{Policy, Query};
use crate::{DeviceTag, DrawnPageOrder, FunctionCps, PageRef, Q, RepAnchorCell};

/// Whether `t` is an earth (PE, PEN, FE).
fn is_earth(t: &PotentialType) -> bool {
    matches!(t, PotentialType::Pe | PotentialType::Pen | PotentialType::Fe)
}

/// Whether `t` is the type of a return or an earth (N, M, L−, PE, PEN, FE): a conductor that feeds nothing, whatever
/// voltage it states (doc 08 §14.6).
pub fn is_return(t: &PotentialType) -> bool {
    is_earth(t) || matches!(t, PotentialType::N | PotentialType::M | PotentialType::LMinus)
}

/// The output voltage of `device` in V (`output_voltage`: the device's own value, else its main part's).
pub(crate) fn output_voltage(q: &Q, device: Id<Device>) -> Option<Dec3> {
    match crate::part_text::tech_value(q, device, "output_voltage")? {
        TechVal::Quantity(v) if v.unit == Unit::V => Some(v.value),
        _ => None,
    }
}

/// The voltage the name of an output states, in V, and its current where the name says it: `+12V`, `24 V`, `5VDC`,
/// `-12 V DC`, `24V'`. A sign says DC. `None` for a name without a voltage and for a 0 V, which is the return of its
/// circuit.
pub fn stated_voltage(name: &str) -> Option<(Dec3, Option<AcDc>)> {
    let name = name.trim();
    let bare = name.strip_prefix(['+', '-', '\u{2212}']);
    let digits_of = bare.unwrap_or(name).trim_start();
    let end = digits_of
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
        .unwrap_or(digits_of.len());
    let (digits, unit) = digits_of.split_at(end);
    let value: Dec3 = digits.replace(',', ".").parse().ok()?;
    let after = unit.trim_start().strip_prefix(['V', 'v'])?.trim_start();
    let word: String = after.chars().take_while(|c| c.is_alphabetic()).collect();
    let current = match word.to_uppercase().as_str() {
        "" => bare.map(|_| AcDc::Dc),
        "DC" => Some(AcDc::Dc),
        "AC" => Some(AcDc::Ac),
        // Another unit or word (`24VA`).
        _ => return None,
    };
    (value > Dec3::ZERO).then_some((value, current))
}

/// The voltage in V at the source output `cp`, and whether it is AC or DC (doc 08 §14.6 rule 1): the voltage its own
/// name states ([`stated_voltage`]), since a supply with several outputs has one output voltage only, else its device's
/// output voltage. DC at a pin of role L+, L− or M, AC at one of L, a phase or N, else as the name says. `None` where
/// neither states a voltage.
pub fn output_at(q: &Q, cp: CpRef) -> Option<(Dec3, Option<AcDc>)> {
    use PotentialType::{L, L1, L2, L3, LMinus, LPlus, M, N};
    let cps = q.get::<FunctionCps>(cp.function);
    let point = cps.iter().find(|c| c.idx == cp.idx);
    let (value, said) = match point.and_then(|c| stated_voltage(&c.designation)) {
        Some(stated) => stated,
        None => (output_voltage(q, q.functions().get(cp.function)?.device?)?, None),
    };
    let ac_dc = match point.and_then(|c| c.potential_role.as_ref()) {
        Some(LPlus | LMinus | M) => Some(AcDc::Dc),
        Some(L | L1 | L2 | L3 | N) => Some(AcDc::Ac),
        _ => said,
    };
    Some((value, ac_dc))
}

/// What feeds a potential (doc 08 §14.4 rule 7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FedFrom {
    /// The supply marks on it (interruption points with an origin), in ID order.
    Marks(Vec<Id<Function>>),
    /// The output pin of a source on it (a power supply, a transformer), the first in CP order.
    Output(CpRef),
    /// Another potential, through a function's pass-through pair.
    Through {
        /// The potential upstream.
        from: PotentialId,
        /// The function between the two.
        via: Id<Function>,
    },
}

/// What feeds the potential `p`; `None` where no supply reaches it.
pub fn fed_from(q: &Q, p: PotentialId) -> Option<FedFrom> {
    let entry = q.get::<PotentialFlow>(p);
    let entry = entry.as_ref().as_ref()?;
    entry.distance?;
    if let Some(up) = entry.upstream {
        return Some(FedFrom::Through {
            from: up.from,
            via: up.function,
        });
    }
    let marks = supply_marks(q, p);
    if !marks.is_empty() {
        return Some(FedFrom::Marks(marks));
    }
    source_output(q, p).map(FedFrom::Output)
}

/// The supply marks on the potential `p`: its interruption points with an origin, in ID order.
pub fn supply_marks(q: &Q, p: PotentialId) -> Vec<Id<Function>> {
    let part = potential_part(q, p);
    let ips = part.get(p).map(|p| p.ips.as_slice()).unwrap_or_default();
    ips.iter()
        .copied()
        .filter(|f| {
            q.functions()
                .get(*f)
                .is_some_and(|f| matches!(&f.kind, FunctionKind::Ip(ip) if ip.external.is_some()))
        })
        .collect()
}

/// Where the supply mark `f` says it comes from, as it prints ("+Supply / -X0"); empty where it names nothing.
pub fn supply_origin(q: &Q, f: Id<Function>) -> String {
    let external = q.functions().get(f).and_then(|f| match &f.kind {
        FunctionKind::Ip(ip) => ip.external,
        _ => None,
    });
    external.map_or_else(String::new, |x| crate::xref::external_text(q, x))
}

/// The first output pin of a source on the potential `p`, in CP order.
pub fn source_output(q: &Q, p: PotentialId) -> Option<CpRef> {
    potential_part(q, p)
        .get(p)?
        .cps
        .iter()
        .find(|cp| {
            q.get::<FunctionLinksOf>(cp.function)
                .source_outputs
                .contains(&cp.idx)
        })
        .copied()
}

/// A device no supply reaches (doc 08 §14.5 rule 1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnfedDevice {
    /// The protective device, or the device with a source output.
    pub device: Id<Device>,
    /// The potentials at its wired input pins, each once, in pin order.
    pub inputs: Vec<PotentialId>,
    /// Whether it protects what is behind it (a breaker, a fuse), a source or not.
    pub protects: bool,
}

/// `unfed_devices()`: the protective devices and the devices with a source output that have a wire and that no supply
/// reaches at any input pin, in drawing order (page, row, column), then by tag. An earth pin is no input: the
/// protective conductor feeds nothing. A source's inputs are the pins that are no outputs of its functions without a
/// contact (its "DC OK" contact is no input); a source without an input (a battery) is a supply of its own. Policy
/// Memo: it runs once per change of the topology, the flow or a wire, when the check or the window asks.
#[derive(Debug)]
pub struct UnfedDevices;

impl Query for UnfedDevices {
    type Key = ();
    type Value = Vec<UnfedDevice>;
    const FAMILY: &'static str = "unfed_devices";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<UnfedDevice>> {
        Arc::new(unfed_devices(q))
    }
}

/// The functions of one device that [`UnfedDevices`] judges, and whether the device is a source.
#[derive(Default)]
struct Judged {
    functions: BTreeSet<Id<Function>>,
    source: bool,
    protects: bool,
}

fn unfed_devices(q: &Q) -> Vec<UnfedDevice> {
    let part = q.get::<PotentialPartition>(());
    let flow = q.get::<FlowBfs>(());
    let mut judged: BTreeMap<Id<Device>, Judged> = BTreeMap::new();
    for (f, links) in part.functions() {
        let source = !links.source_outputs.is_empty();
        if !links.protection && !source {
            continue;
        }
        if let Some(d) = q.functions().get(f).and_then(|x| x.device) {
            let of = judged.entry(d).or_default();
            of.functions.insert(f);
            of.source |= source;
            of.protects |= links.protection;
        }
    }
    let mut out: Vec<(Place, UnfedDevice)> = Vec::new();
    for (device, mut of) in judged {
        if of.source {
            of.functions
                .extend(q.idx().functions_of_device(device).filter(|f| {
                    let links = q.get::<FunctionLinksOf>(*f);
                    links.passes.is_empty() && !links.terminal_contact
                }));
        }
        let mut wired = false;
        let mut fed = false;
        let mut takes_input = false;
        let mut inputs: Vec<PotentialId> = Vec::new();
        for f in &of.functions {
            let links = q.get::<FunctionLinksOf>(*f);
            for cp in q.get::<FunctionCps>(*f).iter() {
                wired |= has_wire(q, *f, cp.idx);
                let earth = cp.potential_role.as_ref().is_some_and(is_earth);
                if earth || !cp.physical || links.source_outputs.contains(&cp.idx) {
                    continue;
                }
                takes_input = true;
                let Some(p) = part.potential_at(EndpointKey::Cp(*f, cp.idx)) else {
                    continue;
                };
                fed |= flow.entries.get(&p.id).is_some_and(|e| e.distance.is_some());
                if !inputs.contains(&p.id) {
                    inputs.push(p.id);
                }
            }
        }
        if wired && takes_input && !fed {
            let unfed = UnfedDevice {
                device,
                inputs,
                protects: of.protects,
            };
            out.push((place(q, device, &of.functions), unfed));
        }
    }
    out.sort_by(|(a, _), (b, _)| {
        (a.0, a.1, a.2)
            .cmp(&(b.0, b.1, b.2))
            .then_with(|| natural_cmp(&a.3, &b.3))
            .then_with(|| a.3.cmp(&b.3))
    });
    out.into_iter().map(|(_, u)| u).collect()
}

/// Whether a wire or a core ends at the CP `idx` of `f`.
fn has_wire(q: &Q, f: Id<Function>, idx: u16) -> bool {
    q.idx().connections_at_cp(f, idx).any(|c| {
        q.connections()
            .get(c)
            .is_some_and(|c| matches!(c.kind, ConnectionKind::Wire | ConnectionKind::Core(_)))
    })
}

/// Where a device is drawn first: page position, row and column (each the greatest number where it has none), then its
/// tag.
type Place = (usize, u32, u32, String);

fn place(q: &Q, device: Id<Device>, functions: &BTreeSet<Id<Function>>) -> Place {
    let order = q.get::<DrawnPageOrder>(());
    let idx = q.idx();
    let (page, row, column) = functions
        .iter()
        .flat_map(|f| idx.reps_of_function(*f))
        .map(|r| {
            let page = q
                .reps()
                .get(r)
                .and_then(|x| order.position(PageRef::Drawn(x.page)));
            let (row, column) = q
                .get::<RepAnchorCell>(r)
                .as_ref()
                .as_ref()
                .map_or((u32::MAX, u32::MAX), |c| (c.row, c.column));
            (page.unwrap_or(usize::MAX), row, column)
        })
        .min()
        .unwrap_or((usize::MAX, u32::MAX, u32::MAX));
    let tag = q
        .get::<DeviceTag>(device)
        .as_ref()
        .as_ref()
        .map(|t| t.short())
        .unwrap_or_default();
    (page, row, column, tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_states_its_voltage() {
        let v = |n: i64| Dec3(n * 1000);
        for (name, stated) in [
            ("+12V", Some((v(12), Some(AcDc::Dc)))),
            ("-12 V", Some((v(12), Some(AcDc::Dc)))),
            ("+24V1", Some((v(24), Some(AcDc::Dc)))),
            ("24V'", Some((v(24), None))),
            ("24 V DC", Some((v(24), Some(AcDc::Dc)))),
            ("230VAC", Some((v(230), Some(AcDc::Ac)))),
            ("3,3V", Some((Dec3(3300), None))),
            // The return of its circuit, and names that state no voltage.
            ("0V", None),
            ("+", None),
            ("+1", None),
            ("L+", None),
            ("24", None),
            ("24VA", None),
            ("V1", None),
            ("", None),
        ] {
            assert_eq!(stated_voltage(name), stated, "{name}");
        }
    }
}
