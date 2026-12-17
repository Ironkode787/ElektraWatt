// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-FL rules of air consumption and force (doc 11 §5.7, §6): EW-FL-018, -019 and -020, each over `air_rows()`,
//! its figures printed as the tables print them (`ew_derive::litres`, `newtons`, `percent`: rounded once, there).

use ew_derive::{AirRows, Q, litres, newtons};
use ew_schema::Kind;

use crate::finding::{Finding, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::device_tag;
use crate::rules::term::full_tag;

/// The name of a device as a finding's subject.
fn subject(q: &Q, d: ew_ids::Id<ew_schema::Device>) -> crate::rules::Named {
    full_tag(q, d, ew_derive::text::record_name(Kind::Device))
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-018

/// EW-FL-018 "Load above the warning share" (doc 11 §6): conflict, o r, warning, device.
pub const LOAD_SHARE: RuleMeta = RuleMeta {
    id: "EW-FL-018",
    message: key!("rule-ew-fl-018"),
    code: "120018",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-018 (doc 11 §5.7 rule 5): an actuator whose load is above the project's warning share of its advancing force,
/// the force at the lowest pressure that reaches port A. One finding, target the actuator; no quick fix.
#[derive(Clone, Copy, Debug)]
pub struct LoadShare;

impl Rule for LoadShare {
    fn meta(&self) -> &'static RuleMeta {
        &LOAD_SHARE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let air = q.get::<AirRows>(());
        let Some(a) = air.actuators.get(&d).filter(|a| a.above(air.load_warning)) else {
            return Vec::new();
        };
        let (Some(load), Some(force), Some(share), Some(p)) = (a.load, a.force_adv, a.load_share(), a.a)
        else {
            return Vec::new();
        };
        vec![
            Finding::new(&LOAD_SHARE, [Target::new(Kind::Device, d)], "duty", subject(q, d))
                .arg("actuator", device_tag(q, d))
                .arg("load", load.to_string())
                .arg("share", (share.0 / 1000).to_string())
                .arg("force", (newtons(force).0 / 1000).to_string())
                .arg("pressure", p.low.to_string())
                .arg("warn", air.load_warning.to_string()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-019

/// EW-FL-019 "Unit too small for its air" (doc 11 §6): conflict, o r, warning, device.
pub const UNIT_FLOW: RuleMeta = RuleMeta {
    id: "EW-FL-019",
    message: key!("rule-ew-fl-019"),
    code: "120019",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-019 (doc 11 §5.7 rule 10): an air-preparation unit that passes more air than its nominal flow, the leakage
/// allowance included. One finding, target the unit; no quick fix.
#[derive(Clone, Copy, Debug)]
pub struct UnitFlow;

impl Rule for UnitFlow {
    fn meta(&self) -> &'static RuleMeta {
        &UNIT_FLOW
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let air = q.get::<AirRows>(());
        let Some(u) = air
            .supplies
            .iter()
            .flat_map(|s| &s.units)
            .find(|u| u.device == d && u.over())
        else {
            return Vec::new();
        };
        let Some(qn) = u.qn else {
            return Vec::new();
        };
        vec![
            Finding::new(&UNIT_FLOW, [Target::new(Kind::Device, d)], "", subject(q, d))
                .arg("unit", device_tag(q, d))
                .arg("approx", if u.approx { "yes" } else { "no" })
                .arg("passes", litres(u.passes, 1).to_string())
                .arg("leakage", air.leakage.to_string())
                .arg("qn", qn.to_string()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-020

/// EW-FL-020 "Valve flow below the speed's need" (doc 11 §6): conflict, o, info, device.
pub const VALVE_FLOW: RuleMeta = RuleMeta {
    id: "EW-FL-020",
    message: key!("rule-ew-fl-020"),
    code: "120020",
    kind: RuleKind::Conflict,
    modes: Modes::letters("o"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-020 (doc 11 §5.7 rule 12): a valve that drives an actuator whose nominal flow is below the flow the actuator's
/// speed needs, at the highest pressure that reaches it. One finding per valve, target the actuator and the valve; no
/// speed is predicted, no quick fix.
#[derive(Clone, Copy, Debug)]
pub struct ValveFlow;

impl Rule for ValveFlow {
    fn meta(&self) -> &'static RuleMeta {
        &VALVE_FLOW
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let air = q.get::<AirRows>(());
        let Some(a) = air.actuators.get(&d) else {
            return Vec::new();
        };
        let (Some(need), Some(speed), Some((_, p))) = (a.flow_needed, a.speed, a.pressure()) else {
            return Vec::new();
        };
        a.short_valves()
            .filter_map(|v| {
                Some(
                    Finding::new(
                        &VALVE_FLOW,
                        [Target::new(Kind::Device, d), Target::new(Kind::Device, v.valve)],
                        "duty",
                        subject(q, d),
                    )
                    .arg("actuator", device_tag(q, d))
                    .arg("need", (litres(need, 0).0 / 1000).to_string())
                    .arg("speed", speed.to_string())
                    .arg("pressure", p.to_string())
                    .arg("valve", device_tag(q, v.valve))
                    .arg("qn", v.qn?.to_string()),
                )
            })
            .collect()
    }
}
