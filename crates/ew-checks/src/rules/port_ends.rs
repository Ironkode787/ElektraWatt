// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-FL-031 and EW-FL-032 (doc 11 §2.8 rules 22 and 23): an end of a pneumatic part against what it meets, and a flow
//! control whose part does not say how it connects.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::part_fields::PartLack;
use ew_derive::{
    CpRef, Joint, JointMisfit, PortEnd, Q, TubeEnd, TubeRow, TubeRows, could_be_joint, end_form, port_device,
    port_mounted, port_name,
};
use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{
    Connection, ContactKind, Device, DeviceState, FluidPortRole, Function, Kind, Part, Representation,
};

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::term::full_tag;
use crate::rules::{device_tag, listed};

/// EW-FL-031 "An end that does not go together with what it meets" (doc 11 §2.8 rule 22): conflict, o r, warning.
pub const END_MISFIT: RuleMeta = RuleMeta {
    id: "EW-FL-031",
    message: key!("rule-ew-fl-031"),
    code: "120031",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-031 (doc 11 §2.8 rule 22): two ends that both go in; a joint the wrong way round at a valve, of an end and a
/// port of two kinds, or of two sizes; an end that goes in at the end of a tube without a fitting that goes on it; one
/// that is connected to nothing; a fitting of another kind than its port takes. Only where a part at the line or the
/// port says what its port is ([`PortEnd::said`]), so that a project whose parts say nothing gets no finding, a fitting
/// at a push-in port excepted. One finding per line or port and per fitting, target the line, else the function.
#[derive(Clone, Copy, Debug)]
pub struct EndMisfit;

/// An end of a line as the messages name it: the port's name and its device's tag.
struct Named {
    port: String,
    device: TextArg,
    subject: TextArg,
}

impl Named {
    fn of(q: &Q, at: CpRef) -> Named {
        let device = port_device(q, at);
        let words = || TextArg::from(ew_derive::text::record_name(Kind::Device));
        Named {
            port: port_name(q, at),
            device: device.map_or_else(words, |d| device_tag(q, d).into()),
            subject: device.map_or_else(words, |d| {
                full_tag(q, d, ew_derive::text::record_name(Kind::Device)).into()
            }),
        }
    }
}

/// A finding of the form `form` about line `line`, whose first end is `a` and whose other is `b`.
fn of_line(
    q: &Q,
    line: &Connection,
    form: &'static str,
    a: (CpRef, &PortEnd),
    b: (CpRef, &PortEnd),
) -> Finding {
    keyed(q, line, (form, form), a, b)
}

/// [`of_line`] of the form and the discriminator `(form, key)`, where a line can have several of one form.
fn keyed(
    q: &Q,
    line: &Connection,
    (form, key): (&'static str, &str),
    a: (CpRef, &PortEnd),
    b: (CpRef, &PortEnd),
) -> Finding {
    let (na, nb) = (Named::of(q, a.0), Named::of(q, b.0));
    let f = Finding::new(
        &END_MISFIT,
        [Target::new(Kind::Connection, line.id)],
        key,
        na.subject,
    )
    .arg("form", form)
    .arg("port", na.port)
    .arg("device", na.device)
    .arg("end", end_form(a.1))
    .arg("other_port", nb.port)
    .arg("other_device", nb.device)
    .arg("other", end_form(b.1));
    match line.page {
        Some(p) => f.on_page(p),
        None => f,
    }
}

/// Whether function `f` is a flow control's (its FnDef's category `FlowControl`).
fn is_flow_control(q: &Q, f: Id<Function>) -> bool {
    (q.functions().get(f))
        .and_then(|x| q.fndefs().get(x.def))
        .is_some_and(|d| d.item.category.0.as_str() == "FlowControl")
}

/// The actuator's port that the tube at function `f`'s ports other than `not` brings the air to, where there is one.
fn actuator_behind(q: &Q, tubes: &[TubeRow], f: Id<Function>, not: u16) -> Option<CpRef> {
    tubes
        .iter()
        .flat_map(|t| [(&t.from, &t.to), (&t.to, &t.from)])
        .filter_map(|(own, far)| Some((CpRef::of(own.at)?, CpRef::of(far.at)?, far.device?)))
        .find(|(own, _, device)| own.function == f && own.idx != not && ew_derive::is_actuator(q, *device))
        .map(|(_, far, _)| far)
}

/// A flow control drawn the wrong way round: the port of the actuator that its end is to go into, and the symbol to
/// turn where Turn it round can.
struct WrongWay {
    actuator: CpRef,
    turns: Option<Id<Representation>>,
}

impl WrongWay {
    /// The finding `f`, naming the actuator's port, with Turn it round as its fix.
    fn said(self, q: &Q, f: Finding) -> Finding {
        let act = Named::of(q, self.actuator);
        let f = f.arg("actuator_port", act.port).arg("actuator", act.device);
        match self.turns {
            Some(rep) => f.with_fix(QuickFix {
                label: text!("fix-turn-round"),
                command: "rep.turn_round".to_owned(),
                params: serde_json::json!({ "rep": rep.to_string() }),
            }),
            None => f,
        }
    }
}

/// Whether the end `end` of a flow control, which goes in, stands at the working port `port` of a valve while the tube
/// at its other port leads to an actuator.
fn away_from_actuator(q: &Q, tubes: &[TubeRow], end: CpRef, port: CpRef) -> Option<WrongWay> {
    let valve = (q.functions().get(port.function))
        .and_then(|f| q.fndefs().get(f.def))
        .is_some_and(|d| d.item.contact_kind == ContactKind::Valve);
    let working = (q.get::<ew_derive::FunctionCps>(port.function).iter()).any(|c| {
        c.idx == port.idx
            && matches!(
                c.port_role,
                Some(FluidPortRole::Working2 | FluidPortRole::Working4)
            )
    });
    if !valve || !working || !is_flow_control(q, end.function) {
        return None;
    }
    let actuator = actuator_behind(q, tubes, end.function, end.idx)?;
    let rep = q.idx().reps_of_function(end.function).next();
    let turns = rep.filter(|r| (q.reps().get(*r)).is_some_and(|r| ew_derive::turnable(q, r).is_ok()));
    Some(WrongWay { actuator, turns })
}

/// The finding of the joint `j`, line `line`: the wrong way round before the two kinds, and those before the two sizes.
fn joint_misfit(q: &Q, tubes: &[TubeRow], line: &Connection, j: Joint) -> Option<Finding> {
    let end = ew_derive::port_end(q, j.end.function, &port_name(q, j.end));
    let port = ew_derive::port_end(q, j.port.function, &port_name(q, j.port));
    if !end.said && !port.said {
        return None;
    }
    let found = |form| of_line(q, line, form, (j.end, &end), (j.port, &port));
    if let Some(turn) = away_from_actuator(q, tubes, j.end, j.port) {
        return Some(turn.said(q, found("round")));
    }
    match ew_derive::joint_misfit(&end, &port)? {
        JointMisfit::Kind => Some(found("kind")),
        JointMisfit::Size(a, b) => Some(
            found("size")
                .arg("size", a.measure())
                .arg("other_size", b.measure()),
        ),
    }
}

/// The fitting set at the end `e` of tube `r` whose kind does not go with the port there
/// ([`ew_derive::fitting_misfit`]: a thread on an equal thread, at a push-in or a barb), with the fix that takes it
/// off.
fn wrong_fitting(q: &Q, r: &TubeRow, e: &TubeEnd) -> Option<Finding> {
    let part = q.parts().get(e.fitting?)?;
    let fitting = ew_derive::fitting_data(&part.item)?;
    if ew_derive::fitting_misfit(fitting, &e.what) != Some(JointMisfit::Kind) {
        return None;
    }
    let (at, (line, at_a)) = (CpRef::of(e.at)?, ew_derive::tube_end_line(q, r, e)?);
    let line = q.connections().get(line)?;
    let own = ew_derive::fitting_end(fitting, &e.what);
    let here = PortEnd::default();
    let key = if at_a { "fitting a" } else { "fitting b" };
    let f = keyed(q, line, ("fitting", key), (at, &e.what), (at, &here))
        .arg("part", part.item.part_number.as_str().to_owned())
        .arg("fitting", end_form(&own))
        .with_fix(QuickFix {
            label: text!("fix-take-fitting-off"),
            command: "fields.set".to_owned(),
            params: serde_json::json!({
                "kind": "connection",
                "path": if at_a { "fitting_a" } else { "fitting_b" },
                "targets": [line.id.to_string()],
                "value": null,
            }),
        });
    Some(f)
}

/// The findings of tube `r`: two ends that both go in, else each end that goes in without a fitting that goes on it
/// ([`ew_derive::wants_fitting`]): a flow control's at the valve is to be turned round first, any other to be screwed
/// in. Beside them each fitting of the wrong kind ([`wrong_fitting`]).
fn tube_misfits(q: &Q, tubes: &[TubeRow], r: &TubeRow, out: &mut Vec<Finding>) {
    out.extend(
        [&r.from, &r.to]
            .into_iter()
            .filter_map(|e| wrong_fitting(q, r, e)),
    );
    let bare = |e: &TubeEnd| e.what.goes_in() && ew_derive::wants_fitting(q, e);
    let line =
        |e: &TubeEnd| ew_derive::tube_end_line(q, r, e).and_then(|(l, _)| q.connections().get(l).cloned());
    let (from, to) = (CpRef::of(r.from.at), CpRef::of(r.to.at));
    if let (true, true, Some(a), Some(b)) = (bare(&r.from), bare(&r.to), from, to) {
        if (r.from.what.said || r.to.what.said)
            && let Some(line) = line(&r.from)
        {
            let why = ew_derive::both_go_in(q, &(a, r.from.what.clone()), &(b, r.to.what.clone()));
            let f = of_line(q, &line, "two", (a, &r.from.what), (b, &r.to.what));
            out.push(f.arg("why", why));
        }
        return;
    }
    for (e, at, far) in [(&r.from, from, to), (&r.to, to, from)] {
        let (true, true, Some(at), Some(line)) = (bare(e), e.what.said, at, line(e)) else {
            continue;
        };
        if let Some(port) = far
            && let Some(turn) = away_from_actuator(q, tubes, at, port)
        {
            let there = PortEnd::default();
            out.push(turn.said(q, of_line(q, &line, "back", (at, &e.what), (port, &there))));
            continue;
        }
        let tag = ew_derive::tube_tag(q, line.id);
        let tag = if tag.is_empty() { "none".to_owned() } else { tag };
        let f = of_line(
            q,
            &line,
            "tube",
            (at, &e.what),
            (far.unwrap_or(at), &PortEnd::default()),
        )
        .arg("tube", tag);
        let screws = r.constituents.len() == 1 && could_be_joint(q, &line).is_some();
        out.push(if screws {
            f.with_fix(QuickFix {
                label: text!("fix-screw-in"),
                command: "fluid.tube.screw_in".to_owned(),
                params: serde_json::json!({ "lines": [line.id.to_string()] }),
            })
        } else {
            f
        });
    }
}

/// The ports that go in, their part saying so, without a line and without a closure, of the functions drawn.
fn in_the_air(q: &Q, out: &mut Vec<Finding>) {
    let goes_in = |part: &Part| {
        let ports = part
            .sections
            .fluid
            .as_ref()
            .map(|f| &f.ports[..])
            .unwrap_or_default();
        ports.iter().any(|p| PortEnd::read(Some(p), false).goes_in())
    };
    let parts: BTreeSet<Id<Part>> = (q.parts().iter())
        .filter(|(_, p)| goes_in(&p.item))
        .map(|(id, _)| id)
        .collect();
    if parts.is_empty() {
        return;
    }
    for (d, device) in q.devices().iter() {
        if device.state == DeviceState::NotFitted
            || !device.parts.iter().any(|u| parts.contains(&u.part.copy))
        {
            continue;
        }
        for f in q.idx().functions_of_device(d) {
            let Some(rep) = q.idx().reps_of_function(f).next() else {
                continue;
            };
            for cp in q.get::<ew_derive::FunctionCps>(f).iter() {
                let end = ew_derive::port_end(q, f, &cp.designation);
                let closed = (q.functions().get(f))
                    .is_some_and(|x| x.cp_overrides.get(&cp.idx).is_some_and(|o| o.closure.is_some()));
                if !end.said
                    || !end.goes_in()
                    || closed
                    || q.idx().connections_at_cp(f, cp.idx).next().is_some()
                {
                    continue;
                }
                let named = Named::of(
                    q,
                    CpRef {
                        function: f,
                        idx: cp.idx,
                    },
                );
                let finding = Finding::new(
                    &END_MISFIT,
                    [Target::new(Kind::Function, f)],
                    format!("air {}", cp.idx),
                    named.subject,
                )
                .arg("form", "air")
                .arg("port", named.port)
                .arg("device", named.device)
                .arg("end", end_form(&end));
                out.push(match q.reps().get(rep) {
                    Some(r) => finding.on_page(r.page),
                    None => finding,
                });
            }
        }
    }
}

impl Rule for EndMisfit {
    fn meta(&self) -> &'static RuleMeta {
        &END_MISFIT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        let tubes = q.get::<TubeRows>(());
        for (_, line) in q.connections().iter() {
            if let Some(j) = port_mounted(q, line) {
                out.extend(joint_misfit(q, &tubes, line, j));
            }
        }
        for r in tubes.iter() {
            tube_misfits(q, &tubes, r, &mut out);
        }
        in_the_air(q, &mut out);
        out
    }
}

/// EW-FL-032 "Flow control drawn in the line, its part does not say how it connects" (doc 11 §2.8 rule 23):
/// completeness, o r, info.
pub const FLOW_CONTROL_SILENT: RuleMeta = RuleMeta {
    id: "EW-FL-032",
    message: key!("rule-ew-fl-032"),
    code: "120032",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-032 (doc 11 §2.8 rule 23): a part of a flow control that says at none of its ports what the port is, names a
/// thread at one of them, and is counted as a part in the line where a tube takes it to an actuator or to a valve's
/// exhaust port. Which of its ports the tube is at decides nothing: the program draws a part that says nothing with
/// port 1 there, whichever port has the thread. One finding per part, naming its uses; it leads to the part's
/// Connection column.
#[derive(Clone, Copy, Debug)]
pub struct FlowControlSilent;

/// The part of device `d` that names a thread at one of its ports and at none of them what the port is.
fn silent_part(q: &Q, d: Id<Device>) -> Option<Id<Part>> {
    let device = q.devices().get(d)?;
    device.parts.iter().map(|u| u.part.copy).find(|copy| {
        let ports = (q.parts().get(*copy))
            .and_then(|p| p.item.sections.fluid.as_ref())
            .map(|f| &f.ports[..])
            .unwrap_or_default();
        ports.iter().any(|p| p.thread.is_some()) && ports.iter().all(|p| p.connection.is_none())
    })
}

impl Rule for FlowControlSilent {
    fn meta(&self) -> &'static RuleMeta {
        &FLOW_CONTROL_SILENT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let screwed_into = |far: CpRef| {
            port_device(q, far).is_some_and(|d| ew_derive::is_actuator(q, d))
                || (q.get::<ew_derive::FunctionCps>(far.function).iter()).any(|c| {
                    c.idx == far.idx
                        && matches!(
                            c.port_role,
                            Some(FluidPortRole::Exhaust3 | FluidPortRole::Exhaust5)
                        )
                })
        };
        let mut uses: BTreeMap<Id<Part>, BTreeSet<Id<Device>>> = BTreeMap::new();
        for t in q.get::<TubeRows>(()).iter() {
            for (own, far) in [(&t.from, &t.to), (&t.to, &t.from)] {
                let (Some(at), Some(there), Some(d)) = (CpRef::of(own.at), CpRef::of(far.at), own.device)
                else {
                    continue;
                };
                if is_flow_control(q, at.function)
                    && screwed_into(there)
                    && let Some(part) = silent_part(q, d)
                {
                    uses.entry(part).or_default().insert(d);
                }
            }
        }
        let mut out = Vec::new();
        for (id, devices) in uses {
            let Some(part) = q.parts().get(id) else { continue };
            let number = part.item.part_number.as_str().to_owned();
            let mut tags: Vec<(String, TextArg)> = (devices.iter())
                .map(|d| (ew_derive::short_tag(q, *d), device_tag(q, *d).into()))
                .collect();
            tags.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
            let targets = std::iter::once(Target::new(Kind::Part, id))
                .chain(devices.iter().map(|d| Target::new(Kind::Device, *d)));
            out.push(
                Finding::new(&FLOW_CONTROL_SILENT, targets, "", number.clone())
                    .arg("part", number)
                    .arg("uses", listed(tags.into_iter().map(|t| t.1)))
                    .keyed_on(&[Target::new(Kind::Part, id)])
                    .lacking(Some(PartLack {
                        copy: id,
                        field: "sections.fluid.ports[].connection",
                    })),
            );
        }
        out
    }
}
