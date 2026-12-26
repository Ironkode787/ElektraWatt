// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-FL pack, its MVP rules (doc 15 §4.5.3, doc 11 §6): EW-FL-001, -002, -004, -011 and -013; and EW-FL-017,
//! -021 and -024.
//!
//! # Determinism
//!
//! Texts name devices by their printed tag (`-201U3-Q1`), ports by their designation and channels as "channel 1 of
//! -201U3"; lists are in position, designation or channel-number order. IDs enter only targets and fingerprints.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{
    ChannelsByCp, FunctionCps, Q, ValveSlot, ValveSlots, driven_device, reached_device, valve_solenoids,
};
use ew_ids::Id;
use ew_schema::{Channel, ContactKind, Device, DeviceState, Function, Kind};

use crate::engine::touched_ids;
use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
use crate::rules::term::full_tag;
use crate::rules::{and_listed, device_tag, listed};

// ---------------------------------------------------------------------------------------------------------
// Shared texts

/// A channel as the messages print it: "channel 1 of -201U3", in the reader's language.
fn channel_text(q: &Q, c: &Channel) -> ew_l10n::Text {
    // The module as the subject prints it: the channel's words keep "device" for a module without a tag.
    ew_derive::text::channel_of_module(c.number.to_string(), device_tag(q, c.module).english())
}

/// The contact kind of a function's FnDef.
fn contact_kind(q: &Q, f: Id<Function>) -> Option<ContactKind> {
    q.functions()
        .get(f)
        .and_then(|f| q.fndefs().get(f.def))
        .map(|d| d.item.contact_kind.clone())
}

/// The functions of a device on a FnDef of contact kind `kind`, in ID order.
fn functions_of_kind(q: &Q, d: Id<Device>, kind: &ContactKind) -> Vec<Id<Function>> {
    let mut out: Vec<Id<Function>> = q
        .idx()
        .functions_of_device(d)
        .filter(|f| contact_kind(q, *f).as_ref() == Some(kind))
        .collect();
    out.sort();
    out
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-001

/// EW-FL-001 "Working port open" (doc 15 §4.5.3): completeness, o r, warning, device.
pub const WORKING_PORT_OPEN: RuleMeta = RuleMeta {
    id: "EW-FL-001",
    message: key!("rule-ew-fl-001"),
    code: "120001",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-FL-001 (FR-FLU-018): per placed valve function (a function on a FnDef of contact kind `valve`
/// with a representation) of a valve not in state `not_fitted`, its working ports (`working2`, `working4`) whose fluid
/// net has no other member and that carry no closure (`fluid.port.close`): one finding listing them, target the
/// function, its fix plugging them all in one step (`check.fix_all` of their `fluid.port.close`).
#[derive(Clone, Copy, Debug)]
pub struct WorkingPortOpen;

impl Rule for WorkingPortOpen {
    fn meta(&self) -> &'static RuleMeta {
        &WORKING_PORT_OPEN
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for f in functions_of_kind(q, d, &ContactKind::Valve) {
            if q.idx().reps_of_function(f).next().is_none() {
                continue;
            }
            let ports = ew_derive::open_working_ports(q, f);
            let open: Vec<String> = ports.iter().map(|(_, designation)| designation.clone()).collect();
            // A rack run plugged them one by one from a menu it found by chance: the fix plugs them all.
            let plugs: Vec<serde_json::Value> = ports
                .iter()
                .map(|(idx, _)| {
                    serde_json::json!({ "cmd": "fluid.port.close", "params": {
                        "function": f.to_string(), "idx": idx, "closure": { "kind": "plug" } } })
                })
                .collect();
            let fix = QuickFix {
                label: text!("fix-plug-open-ports"),
                command: "check.fix_all".to_owned(),
                params: serde_json::json!({ "fixes": plugs }),
            };
            let valve = device_tag(q, d);
            let finding = match open.as_slice() {
                [] => continue,
                [port] => Finding::new(
                    &WORKING_PORT_OPEN,
                    [Target::new(Kind::Function, f)],
                    "open",
                    full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                )
                .arg("form", "one")
                .arg("port", port.clone()),
                ports => Finding::new(
                    &WORKING_PORT_OPEN,
                    [Target::new(Kind::Function, f)],
                    "open",
                    full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                )
                .arg("form", "many")
                .arg("ports", and_listed(ports.iter().cloned())),
            };
            out.push(finding.arg("valve", valve).with_fix(fix));
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-002

/// EW-FL-002 "Solenoids and their outputs" (doc 15 §4.5.3): conflict, o r, error (excess) / warning (unbound),
/// device.
pub const COIL_BINDINGS: RuleMeta = RuleMeta {
    id: "EW-FL-002",
    message: key!("rule-ew-fl-002"),
    code: "120002",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-FL-002 (FR-FLU-017, FI-03): per valve whose valve part declares solenoids and that has internal
/// coils (non-physical CPs of functions on a FnDef of contact kind `coil`; physical coils are skipped): an internal
/// coil CP of a declared solenoid that more than one channel binds (error), a channel bound to an internal coil the
/// part does not declare (error), and, on a valve in state `used`, a declared solenoid whose internal coil no channel
/// binds (warning). Spare, reserved and not-fitted valves give no warning.
#[derive(Clone, Copy, Debug)]
pub struct CoilBindings;

impl Rule for CoilBindings {
    fn meta(&self) -> &'static RuleMeta {
        &COIL_BINDINGS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let Some(dev) = q.devices().get(d) else {
            return Vec::new();
        };
        let parts = q.parts();
        let Some(declared) = dev.parts.iter().find_map(|u| {
            parts
                .get(u.part.copy)
                .and_then(|c| valve_solenoids(&c.item).map(<[_]>::to_vec))
        }) else {
            return Vec::new();
        };
        // the internal coil CPs: (designation, function, index), in function and index order
        let mut coils: Vec<(String, Id<Function>, u16)> = Vec::new();
        for f in functions_of_kind(q, d, &ContactKind::Coil) {
            for cp in q.get::<FunctionCps>(f).iter().filter(|cp| !cp.physical) {
                coils.push((cp.designation.clone(), f, cp.idx));
            }
        }
        if coils.is_empty() {
            return Vec::new();
        }
        let bound = q.get::<ChannelsByCp>(());
        let channels = q.table::<Channel>();
        let valve = device_tag(q, d);
        let mut out = Vec::new();
        let mut served: BTreeSet<String> = BTreeSet::new();
        for (designation, f, idx) in &coils {
            let mut at: Vec<(u16, Id<Channel>, Channel)> = bound
                .at_cp(*f, *idx)
                .filter_map(|c| channels.get(c).map(|x| (x.number, c, Channel::clone(x))))
                .collect();
            at.sort_by_key(|(n, c, _)| (*n, *c));
            let declares = declared.iter().any(|s| s.as_str() == designation);
            if declares && !at.is_empty() {
                served.insert(designation.clone());
            }
            if declares && at.len() > 1 {
                let names: Vec<ew_l10n::Text> = at.iter().map(|(_, _, c)| channel_text(q, c)).collect();
                let mut targets = vec![Target::new(Kind::Function, *f)];
                targets.extend(at.iter().map(|(_, c, _)| Target::new(Kind::Channel, *c)));
                out.push(
                    Finding::new(
                        &COIL_BINDINGS,
                        targets,
                        format!("excess:{designation}"),
                        full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                    )
                    .arg("form", "excess")
                    .arg("valve", valve.clone())
                    .arg("solenoid", designation.clone())
                    .arg("count", at.len().to_string())
                    .arg("channels", listed(names)),
                );
            }
            if !declares {
                for (_, c, ch) in &at {
                    out.push(
                        Finding::new(
                            &COIL_BINDINGS,
                            [Target::new(Kind::Function, *f), Target::new(Kind::Channel, *c)],
                            "undeclared",
                            full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                        )
                        .arg("form", "undeclared")
                        .arg("valve", valve.clone())
                        .arg("channel", channel_text(q, ch)),
                    );
                }
            }
        }
        if ew_derive::counted_state(q, d) == DeviceState::Used {
            for s in &declared {
                // A multipin terminal's valve is served by the output wired to its plug pin.
                if served.contains(s.as_str())
                    || ew_derive::wired_solenoid_channel(q, d, s.as_str()).is_some()
                {
                    continue;
                }
                out.push(
                    Finding::new(
                        &COIL_BINDINGS,
                        [Target::new(Kind::Device, d)],
                        format!("unbound:{s}"),
                        full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
                    )
                    .with_severity(Severity::Warning)
                    .arg("form", "unbound")
                    .arg("valve", valve.clone())
                    .arg("solenoid", s.as_str()),
                );
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-004

/// EW-FL-004 "Spare positions" (doc 15 §4.5.3): hygiene, o r (O2), info, device.
pub const SPARE_POSITIONS: RuleMeta = RuleMeta {
    id: "EW-FL-004",
    message: key!("rule-ew-fl-004"),
    code: "120004",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-FL-004 (FR-FLU-017): one finding per position of a module that holds a spare valve or a blanking
/// plate (`valve_slots`), target the valve or the plate. It runs in the release run too, where it counts as EF-14.
#[derive(Clone, Copy, Debug)]
pub struct SparePositions;

impl Rule for SparePositions {
    fn meta(&self) -> &'static RuleMeta {
        &SPARE_POSITIONS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(m) = *scope else {
            return Vec::new();
        };
        let slots = q.get::<ValveSlots>(m);
        let module = device_tag(q, m);
        let mut out = Vec::new();
        for (i, slot) in slots.slots.iter().enumerate() {
            let p = (i + 1).to_string();
            let (device, form) = match slot {
                ValveSlot::Valve {
                    device,
                    state: DeviceState::Spare,
                } => (*device, "valve"),
                ValveSlot::Blank { device } => (*device, "blank"),
                _ => continue,
            };
            if !ew_derive::is_fitted(q, device) {
                continue;
            }
            out.push(
                Finding::new(
                    &SPARE_POSITIONS,
                    [Target::new(Kind::Device, device)],
                    form,
                    full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device)),
                )
                .arg("form", form)
                .arg("module", module.clone())
                .arg("position", p)
                .arg("device", device_tag(q, device)),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-011

/// EW-FL-011 "`Drives` target mismatch" (doc 15 §4.5.3): conflict, o, warning, device.
pub const DRIVES_MISMATCH: RuleMeta = RuleMeta {
    id: "EW-FL-011",
    message: key!("rule-ew-fl-011"),
    code: "120011",
    kind: RuleKind::Conflict,
    modes: Modes::letters("o"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-FL-011 (FR-FLU-029): a valve with a `drives` link whose target differs from the device its
/// working-port lines reach (`reached_device`), when that device exists; target the valve.
#[derive(Clone, Copy, Debug)]
pub struct DrivesMismatch;

impl Rule for DrivesMismatch {
    fn meta(&self) -> &'static RuleMeta {
        &DRIVES_MISMATCH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let (Some(target), Some(reached)) = (driven_device(q, d), reached_device(q, d)) else {
            return Vec::new();
        };
        if target == reached {
            return Vec::new();
        }
        let (valve, target, reached) = (device_tag(q, d), device_tag(q, target), device_tag(q, reached));
        vec![
            Finding::new(
                &DRIVES_MISMATCH,
                [Target::new(Kind::Device, d)],
                "drives",
                full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
            )
            .arg("valve", valve)
            .arg("target", target)
            .arg("device", reached),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-013

/// EW-FL-013 "Occupancy" (doc 15 §4.5.3): conflict, p o, error (empty: warning), device.
pub const OCCUPANCY: RuleMeta = RuleMeta {
    id: "EW-FL-013",
    message: key!("rule-ew-fl-013"),
    code: "120013",
    kind: RuleKind::Conflict,
    modes: Modes::letters("po"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// The modules among a device's children, by position: position → modules in ID order.
fn modules_by_position(q: &Q, parent: Id<Device>) -> BTreeMap<u32, Vec<Id<Device>>> {
    let devices = q.devices();
    let mut out: BTreeMap<u32, Vec<Id<Device>>> = BTreeMap::new();
    let mut children: Vec<Id<Device>> = q.idx().device_children(parent).collect();
    children.sort();
    for c in children {
        if ew_derive::valve_positions(q, c).is_none() {
            continue;
        }
        if let Some(p) = devices.get(c).and_then(|d| d.position) {
            out.entry(p).or_default().push(c);
        }
    }
    out
}

/// The device a position of a module is held by, if any.
fn holder(slot: &ValveSlot) -> Option<Id<Device>> {
    match slot {
        ValveSlot::Valve { device, .. } | ValveSlot::Blank { device } => Some(*device),
        ValveSlot::Empty => None,
    }
}

/// "<parent>: position <p> holds both <a> and <b>", target `b`.
fn both(q: &Q, parent: Id<Device>, p: u32, a: Id<Device>, b: Id<Device>, form: &str) -> Finding {
    let (parent_t, a_t, b_t) = (device_tag(q, parent), device_tag(q, a), device_tag(q, b));
    Finding::new(
        &OCCUPANCY,
        [Target::new(Kind::Device, b)],
        form,
        full_tag(q, b, ew_derive::text::record_name(ew_schema::Kind::Device)),
    )
    .arg("form", form)
    .arg("parent", parent_t)
    .arg("position", p.to_string())
    .arg("a", a_t)
    .arg("b", b_t)
}

/// "<module>: position <p> is outside its <n> valve positions", target the child; `tail` is the refusal's
/// proposal (`; free positions: 1, 3` or `; every position is taken`), empty in a report.
fn outside(q: &Q, module: Id<Device>, n: u16, p: u32, child: Id<Device>, tail: (&str, String)) -> Finding {
    let module_t = device_tag(q, module);
    let (form, free) = tail;
    Finding::new(
        &OCCUPANCY,
        [Target::new(Kind::Device, child)],
        "outside",
        full_tag(q, child, ew_derive::text::record_name(ew_schema::Kind::Device)),
    )
    .arg("form", form)
    .arg("module", module_t)
    .arg("position", p.to_string())
    .arg("count", n.to_string())
    .arg("free", free)
}

/// The part that holds position `position` of module `module` of a valve terminal drawn in parts (`ew_derive::cell_part`);
/// `None` for a terminal not drawn in parts.
fn part_holding(q: &Q, module: Id<Device>, position: u32) -> Option<ew_derive::TerminalPart> {
    let terminal = if ew_derive::is_fluid_terminal(q, module) {
        module
    } else {
        q.devices().get(module)?.parent?
    };
    if !ew_derive::is_split(&ew_derive::terminal_parts(q, terminal)) {
        return None;
    }
    let cell = ew_derive::terminal_cells(q, terminal)
        .iter()
        .position(|c| c.module == module && c.position == position)?;
    ew_derive::cell_part(q, terminal, cell)
}

/// EW-FL-013 (FR-FLU-027, FI-02, FI-07): per module (`valve_slots`), a second child at a position (T13)
/// and a child outside 1 … n (T12), errors, and each empty position (T19), a warning; per device, two modules of its
/// children at one position (FI-07, T13), an error. Prevent mode refuses a batch that puts a touched device at a held
/// position or outside its module's positions (the two error cases), the latter with the free positions or "every
/// position is taken".
#[derive(Clone, Copy, Debug)]
pub struct Occupancy;

impl Rule for Occupancy {
    fn meta(&self) -> &'static RuleMeta {
        &OCCUPANCY
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let slots = q.get::<ValveSlots>(d);
        for (p, child) in &slots.second {
            if let Some(a) = usize::try_from(*p)
                .ok()
                .and_then(|p| slots.slots.get(p - 1))
                .and_then(holder)
            {
                out.push(both(q, d, *p, a, *child, "both"));
            }
        }
        for (p, child) in &slots.outside {
            out.push(outside(q, d, slots.count, *p, *child, ("outside", String::new())));
        }
        let module = device_tag(q, d);
        for (i, slot) in slots.slots.iter().enumerate() {
            if *slot != ValveSlot::Empty || !ew_derive::is_fitted(q, d) {
                continue;
            }
            let p = i + 1;
            // On a terminal drawn in parts the finding shows the box of the part that holds the position (doc 11 §3.2,
            // *A terminal over several pages*, rule 13), keyed on the module as before.
            let part = u32::try_from(p).ok().and_then(|p| part_holding(q, d, p));
            let target = part.as_ref().map_or(Target::new(Kind::Device, d), |part| {
                Target::new(Kind::Representation, part.rep)
            });
            let mut finding = Finding::new(
                &OCCUPANCY,
                [target],
                format!("empty:{p}"),
                full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device)),
            );
            if let Some(part) = &part {
                finding = finding
                    .keyed_on(&[Target::new(Kind::Device, d)])
                    .on_page(part.page);
            }
            out.push(
                finding
                    .with_severity(Severity::Warning)
                    .arg("form", "empty")
                    .arg("module", module.clone())
                    .arg("position", p.to_string())
                    // A re-test searched the parts for a blanking plate: the fix fits one, Fix all every one.
                    .with_fix(QuickFix {
                        label: text!("fix-blank-position", p.to_string()),
                        command: "valve.set_occupancy".to_owned(),
                        params: serde_json::json!({ "module": d.to_string(), "position": p,
                        "occupancy": { "blank": {} } }),
                    }),
            );
        }
        for (p, modules) in modules_by_position(q, d) {
            if let [a, rest @ ..] = modules.as_slice() {
                for b in rest {
                    out.push(both(q, d, p, *a, *b, "modules"));
                }
            }
        }
        out
    }

    fn prevent(&self, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
        let devices = after.devices();
        let mut out = Vec::new();
        for t in touched_ids::<Device>(touched, Kind::Device) {
            let Some(dev) = devices.get(t) else { continue };
            let (Some(parent), Some(p)) = (dev.parent, dev.position) else {
                continue;
            };
            let unchanged = before
                .devices()
                .get(t)
                .is_some_and(|b| b.parent == dev.parent && b.position == dev.position);
            if unchanged {
                continue;
            }
            // FI-02: a valve or plate at a held position, or outside the module's positions
            let slots = after.get::<ValveSlots>(parent);
            if slots.outside.contains(&(p, t)) {
                let free: Vec<String> = slots
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| **s == ValveSlot::Empty)
                    .map(|(i, _)| (i + 1).to_string())
                    .collect();
                let tail = if free.is_empty() {
                    ("outside_full", String::new())
                } else {
                    ("outside_free", free.join(", "))
                };
                out.push(outside(after, parent, slots.count, p, t, tail));
            }
            // whatever the IDs' order: the touched child may be the holder (the lower ID) or a second child
            let held_by = usize::try_from(p)
                .ok()
                .and_then(|i| slots.slots.get(i.wrapping_sub(1)))
                .and_then(holder);
            let other = if slots.second.contains(&(p, t)) {
                held_by
            } else if held_by == Some(t) {
                slots.second.iter().find(|(at, _)| *at == p).map(|(_, b)| *b)
            } else {
                None
            };
            if let Some(a) = other {
                out.push(both(after, parent, p, a, t, "both"));
            }
            // FI-07: a module at a position another module of the same parent holds
            if ew_derive::valve_positions(after, t).is_some()
                && let Some(others) = modules_by_position(after, parent).get(&p)
                && let Some(a) = others.iter().find(|m| **m != t)
            {
                out.push(both(after, parent, p, *a, t, "modules"));
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-017

/// EW-FL-017 "Sensor without an input" (doc 11 §6): completeness, o r, warning, device.
pub const SENSOR_WITHOUT_INPUT: RuleMeta = RuleMeta {
    id: "EW-FL-017",
    message: key!("rule-ew-fl-017"),
    code: "120017",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-017 (doc 11 §3.4 rule 8): a sensor mounted on an actuator (a `senses` link from it) whose signal reaches no
/// input: no channel's target, manual or traced, is a function of it. One finding per sensor, target the sensor, naming
/// its position and its actuator. Its quick fix plugs it into the first free input in the order offered (doc 10 §3.3:
/// the station of the valves that drive its actuator first), one `sensor.connect`; with no free input it offers none.
/// A sensor wired to terminals that lead to nothing in this project ([`ew_derive::leaves_at`]) is an information that
/// names them, without a fix: another's control reads it, and plugging it in would give it a second way.
#[derive(Clone, Copy, Debug)]
pub struct SensorWithoutInput;

impl Rule for SensorWithoutInput {
    fn meta(&self) -> &'static RuleMeta {
        &SENSOR_WITHOUT_INPUT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let Some(ew_derive::Mount {
            actuator,
            at: Some(at),
            ..
        }) = ew_derive::mount_of(q, d)
        else {
            return Vec::new();
        };
        if ew_derive::sensor_input(q, d).is_some() || !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let mut f = Finding::new(
            &SENSOR_WITHOUT_INPUT,
            [Target::new(Kind::Device, d)],
            "",
            full_tag(q, d, ew_derive::text::record_name(Kind::Device)),
        )
        .arg("sensor", device_tag(q, d))
        .arg("actuator", device_tag(q, actuator))
        .arg("position", ew_derive::text::sensor_position(&at));
        let leaves = ew_derive::leaves_at(q, d, &ew_derive::short_names(q));
        if !leaves.is_empty() {
            return vec![
                f.arg("form", "leaves")
                    .arg("terminals", leaves.join(", "))
                    .with_severity(Severity::Info),
            ];
        }
        f = f.arg("form", "open");
        let first = ew_derive::driving_station(q, actuator);
        if let Some(free) = ew_derive::free_inputs(q, first).first() {
            f = f.with_fix(QuickFix {
                label: text!(
                    "fix-plug-sensor",
                    free.address.clone(),
                    device_tag(q, free.station)
                ),
                command: "sensor.connect".to_owned(),
                params: serde_json::json!({
                    "sensors": [{"sensor": d.to_string(), "input": free.channel.to_string()}],
                }),
            });
        }
        vec![f]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-024

/// EW-FL-024 "Mount that goes round" (doc 11 §6): conflict, o r, error, device.
pub const MOUNT_GOES_ROUND: RuleMeta = RuleMeta {
    id: "EW-FL-024",
    message: key!("rule-ew-fl-024"),
    code: "120024",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-024 (ADR-0009 amendment 11, doc 11 §3.4 rule 14): a `senses` link that closes a round, which a file edited by
/// hand or written by an older build holds and no edit makes: the device is mounted on itself, or on one that takes its
/// structure from it. The mount counts for nothing ([`ew_derive::round_free`]). One finding per link, target the
/// mounted device; its quick fix removes the link.
#[derive(Clone, Copy, Debug)]
pub struct MountGoesRound;

impl Rule for MountGoesRound {
    fn meta(&self) -> &'static RuleMeta {
        &MOUNT_GOES_ROUND
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        (q.get::<ew_derive::SensorMounts>(()).rounds.iter())
            .filter(|m| m.sensor == d)
            .map(|m| {
                Finding::new(
                    &MOUNT_GOES_ROUND,
                    [Target::new(Kind::Device, d)],
                    m.link.to_string(),
                    full_tag(q, d, ew_derive::text::record_name(Kind::Device)),
                )
                .arg("form", if m.actuator == d { "itself" } else { "round" })
                .arg("sensor", device_tag(q, d))
                .arg("actuator", device_tag(q, m.actuator))
                .with_fix(QuickFix {
                    label: text!("fix-remove-mount"),
                    command: "edit.delete".to_owned(),
                    params: serde_json::json!({
                        "targets": [{"kind": "device_link", "id": m.link.to_string()}],
                    }),
                })
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-027

/// EW-FL-027 "Plug without part" (doc 11 §8.4 rule 12): completeness, o r, warning, device.
pub const PLUG_WITHOUT_PART: RuleMeta = RuleMeta {
    id: "EW-FL-027",
    message: key!("rule-ew-fl-027"),
    code: "120027",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-027 (doc 11 §8.4 rule 12): a device with ports closed by a plug that has no part, so that no parts list has the
/// plug: EW-CORE-041's case for what closes a port. One finding per device, target the device, naming its ports; the
/// parts come from Propose fittings…, which knows the libraries, so it has no quick fix.
#[derive(Clone, Copy, Debug)]
pub struct PlugWithoutPart;

impl Rule for PlugWithoutPart {
    fn meta(&self) -> &'static RuleMeta {
        &PLUG_WITHOUT_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fitted(q, d) {
            return Vec::new();
        }
        let mut ports: Vec<String> = (q.idx().functions_of_device(d))
            .flat_map(|f| ew_derive::closed_ports(q, f))
            .filter(|c| c.part.is_none() && c.kind != ew_schema::ClosureKind::Silencer)
            .map(|c| c.port)
            .collect();
        if ports.is_empty() {
            return Vec::new();
        }
        ports.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        let name = full_tag(q, d, ew_derive::text::record_name(Kind::Device));
        vec![
            Finding::new(&PLUG_WITHOUT_PART, [Target::new(Kind::Device, d)], "", name)
                .arg("form", if ports.len() == 1 { "one" } else { "more" })
                .arg("device", device_tag(q, d))
                .arg("ports", and_listed(ports)),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-029

/// EW-FL-029 "Valve and terminal disagree about a port" (doc 11 §6): conflict, o r, warning, device.
pub const PORT_DISAGREES: RuleMeta = RuleMeta {
    id: "EW-FL-029",
    message: key!("rule-ew-fl-029"),
    code: "120029",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-029 (doc 11 §2.6 rule 7): a valve at a position of a terminal whose own part says a port to be another thing
/// than the terminal's part does ([`ew_derive::port_disagreements`]). The lists read the terminal's. One finding per
/// valve and pair of connections, naming the ports; target the valve. No quick fix: which part is wrong is the person's
/// to say.
#[derive(Clone, Copy, Debug)]
pub struct PortDisagrees;

impl Rule for PortDisagrees {
    fn meta(&self) -> &'static RuleMeta {
        &PORT_DISAGREES
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let Some(terminal) = q.devices().get(d).and_then(|x| x.parent) else {
            return Vec::new();
        };
        let mut pairs: Vec<(ew_derive::PortEnd, ew_derive::PortEnd, Vec<String>)> = Vec::new();
        for f in q.idx().functions_of_device(d) {
            for (port, own, base) in ew_derive::port_disagreements(q, f) {
                match pairs.iter_mut().find(|(o, b, _)| (o, b) == (&own, &base)) {
                    Some((_, _, ports)) => ports.push(port),
                    None => pairs.push((own, base, vec![port])),
                }
            }
        }
        let name = full_tag(q, d, ew_derive::text::record_name(Kind::Device));
        (pairs.into_iter())
            .map(|(own, base, mut ports)| {
                ports.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
                Finding::new(
                    &PORT_DISAGREES,
                    [Target::new(Kind::Device, d)],
                    ports.join(" "),
                    name.clone(),
                )
                .arg("form", if ports.len() == 1 { "one" } else { "more" })
                .arg("valve", device_tag(q, d))
                .arg("ports", and_listed(ports))
                .arg("own", own.words())
                .arg("terminal", device_tag(q, terminal))
                .arg("base", base.words())
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-030

/// EW-FL-030 "Threaded port without a fitting" (doc 11 §6): completeness, o r, warning, project.
pub const PORT_WITHOUT_FITTING: RuleMeta = RuleMeta {
    id: "EW-FL-030",
    message: key!("rule-ew-fl-030"),
    code: "120030",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-030 (doc 11 §2.4 rule 8): a tube that ends at a threaded port without a fitting there
/// ([`ew_derive::tube_ends`], which Propose fittings… reads too), so that no parts list has the fitting. A tube
/// without an outer diameter is EW-FL-007's alone: Propose fittings… has no fitting for it; one at an end that goes
/// into a port itself ([`ew_derive::OpenEnd::external`]) is EW-FL-031's. A tube at a port of which the device's part
/// says neither a thread nor a push-in size ([`ew_derive::NotProposed::NoThread`]) wants the port's data first, and
/// is named too. One finding per device and cause, naming its ports; target the device. No quick fix: the parts come
/// from Propose fittings…, which knows the libraries.
#[derive(Clone, Copy, Debug)]
pub struct PortWithoutFitting;

impl Rule for PortWithoutFitting {
    fn meta(&self) -> &'static RuleMeta {
        &PORT_WITHOUT_FITTING
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let (mut open, mut listed) = ew_derive::tube_ends(q, &[]);
        open.retain(|e| !e.external);
        listed.retain(|e| e.why == ew_derive::NotProposed::NoThread);
        let ends = (open.into_iter().map(|e| (e.at, false))).chain(listed.into_iter().map(|e| (e.at, true)));
        // By device, and whether the port's data are missing.
        let mut devices: BTreeMap<(Id<Device>, bool), BTreeSet<String>> = BTreeMap::new();
        for ((d, port), no_data) in ends {
            devices.entry((d, no_data)).or_default().insert(port);
        }
        (devices.into_iter())
            .map(|((d, no_data), ports)| {
                let mut ports: Vec<String> = ports.into_iter().collect();
                ports.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
                let name = full_tag(q, d, ew_derive::text::record_name(Kind::Device));
                let form = match (no_data, ports.len()) {
                    (false, 1) => "one",
                    (false, _) => "more",
                    (true, 1) => "no_data_one",
                    (true, _) => "no_data_more",
                };
                let cause = if no_data { "no_data" } else { "" };
                Finding::new(&PORT_WITHOUT_FITTING, [Target::new(Kind::Device, d)], cause, name)
                    .arg("form", form)
                    .arg("device", device_tag(q, d))
                    .arg("ports", and_listed(ports))
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-028

/// EW-FL-028 "Cylinder drawn without a magnet" (doc 11 §8.4 rule 20): conflict, o r, info, device.
pub const NO_MAGNET: RuleMeta = RuleMeta {
    id: "EW-FL-028",
    message: key!("rule-ew-fl-028"),
    code: "120028",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-028 (doc 11 §8.4 rule 20): a cylinder sensor mounted on a cylinder whose function is the plain double-acting one
/// (category `CylinderFluid`, `DoubleActing`, `Cylinder`), the one kind that has a magnetic twin, so that its choice
/// says that the piston has no magnet. Of every other actuator the program does not know it. One finding per sensor,
/// target the sensor.
#[derive(Clone, Copy, Debug)]
pub struct NoMagnet;

impl Rule for NoMagnet {
    fn meta(&self) -> &'static RuleMeta {
        &NO_MAGNET
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        let Some(mount) = ew_derive::mount_of(q, d) else {
            return Vec::new();
        };
        let plain = (*q.get::<ew_derive::MainFunction>(mount.actuator))
            .and_then(|f| q.fndefs().get(q.functions().get(f)?.def))
            .is_some_and(|def| {
                let (kind, acting, piston) = &def.item.category;
                [kind, acting, piston].map(|c| c.as_str()) == ["CylinderFluid", "DoubleActing", "Cylinder"]
            });
        if !plain {
            return Vec::new();
        }
        let name = full_tag(q, d, ew_derive::text::record_name(Kind::Device));
        vec![
            Finding::new(&NO_MAGNET, [Target::new(Kind::Device, d)], "", name)
                .arg("sensor", device_tag(q, d))
                .arg("actuator", device_tag(q, mount.actuator)),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-FL-021

/// EW-FL-021 "Valve terminal not drawn whole" (doc 11 §6): completeness, o r, warning, an error at a release, device.
pub const TERMINAL_NOT_WHOLE: RuleMeta = RuleMeta {
    id: "EW-FL-021",
    message: key!("rule-ew-fl-021"),
    code: "120021",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-FL-021 (FR-FLU-047, doc 11 §3.2, *A terminal over several pages*, rule 13): a valve terminal drawn as its
/// positions in parts that break rule 2 (in ID order not beginning at 1 and rising within its cells, or a box without
/// a first position beside them: the pages of the boxes at fault; one part alone not beginning at 1: its position and
/// page; two parts on one page), else with a box that leaves
/// its page's drawing area where it stands, split or not (its positions, and how many fit there). One finding per
/// terminal, its target the first box at fault, so that Show opens its page. Its quick fix, Continue the drawing, is
/// one `valve_terminal.draw_parts` ([`continue_drawing`]); where the section has no free page number for the new pages
/// it offers none, and the message says so.
#[derive(Clone, Copy, Debug)]
pub struct TerminalNotWhole;

impl Rule for TerminalNotWhole {
    fn meta(&self) -> &'static RuleMeta {
        &TERMINAL_NOT_WHOLE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(d) = *scope else {
            return Vec::new();
        };
        if !ew_derive::is_fluid_terminal(q, d) {
            return Vec::new();
        }
        let mut parts = ew_derive::terminal_parts(q, d);
        if parts.is_empty() {
            return Vec::new();
        }
        let n = ew_derive::terminal_cells(q, d).len();
        let folio = |page: Id<ew_schema::Page>| {
            q.pages()
                .get(page)
                .map(|p| ew_derive::folio_label(p))
                .unwrap_or_default()
        };
        let finding = |p: &ew_derive::TerminalPart, form: &'static str| {
            Finding::new(
                &TERMINAL_NOT_WHOLE,
                [Target::new(Kind::Representation, p.rep)],
                "",
                full_tag(q, d, ew_derive::text::record_name(Kind::Device)),
            )
            // One finding per terminal, whichever box is at fault: a waiver follows the terminal.
            .keyed_on(&[Target::new(Kind::Device, d)])
            .on_page(p.page)
            .arg("form", form)
            .arg("terminal", device_tag(q, d))
            .at_release(Severity::Error)
        };
        let found = if ew_derive::is_split(&parts) {
            // Rule 2, in ID order: each box begins after the one before, at 1 first, within the cells.
            parts.sort_by_key(|p| p.rep);
            let mut before: Option<u32> = None;
            let order: Vec<&ew_derive::TerminalPart> = parts
                .iter()
                .filter(|p| {
                    let rises = p.first_position.is_some_and(|f| {
                        let after = before.map_or(f == 1, |b| f > b);
                        before = Some(before.map_or(f, |b| b.max(f)));
                        after && usize::try_from(f).is_ok_and(|f| f <= n)
                    });
                    !rises
                })
                .collect();
            let mut pages = BTreeSet::new();
            let twice = parts.iter().find(|p| !pages.insert(p.page));
            match (order.first(), twice) {
                // One part alone that does not begin at 1 (a copy of a page that held a later part): no parts in order.
                (Some(first), _) if parts.len() == 1 => Some(
                    finding(first, "first")
                        .arg("first", first.first_position.unwrap_or_default().to_string())
                        .arg("page", folio(first.page)),
                ),
                (Some(first), _) => {
                    let mut at: Vec<String> = order.iter().map(|p| folio(p.page)).collect();
                    at.dedup();
                    Some(finding(first, "order").arg("pages", at.join(", ")))
                }
                (None, Some(p)) => Some(finding(p, "page").arg("page", folio(p.page))),
                (None, None) => None,
            }
        } else {
            None
        };
        let found = found.or_else(|| {
            // A box that leaves its page's drawing area where it stands, by beginnings.
            parts.sort_by_key(|p| (p.cells.start, p.rep));
            parts.iter().find_map(|p| {
                let rep = q.reps().get(p.rep)?;
                let (frame, held) = ew_derive::box_part_frame(q, rep)?;
                let room = ew_derive::PartRoom::on_page(q, p.page, Some(d))?.area_only();
                if held.is_empty() || room.fits(&frame, held.len()) {
                    return None;
                }
                let fit = room.fitting(&frame, held.len());
                let form = match (held.len(), fit) {
                    (1, _) => "area_one",
                    (_, 0) => "area_none",
                    _ => "area",
                };
                Some(
                    finding(p, form)
                        .arg("first", (held.start + 1).to_string())
                        .arg("last", held.end.to_string())
                        .arg("page", folio(p.page))
                        .arg("fit", fit.to_string()),
                )
            })
        });
        let Some(found) = found else {
            return Vec::new();
        };
        vec![match continue_drawing(q, d) {
            Ok(params) => found
                .arg("after_kind", "none")
                .arg("after", "")
                .with_fix(QuickFix {
                    label: text!("fix-continue-drawing"),
                    command: "valve_terminal.draw_parts".to_owned(),
                    params,
                }),
            Err(page) => found
                .arg("after_kind", "some")
                .arg("after", text!("terminal-parts-no-folio", folio(page))),
        }]
    }
}

/// EW-FL-021's Continue the drawing (doc 11 §3.2, *A terminal over several pages*, rule 13): the `valve_terminal.draw_parts`
/// of terminal `d` with its parts by their beginnings ([`ew_derive::drawn_parts`]: a part holding no cell and a box
/// without a first position left out), the parts before the first one at fault keeping their beginnings and pages,
/// and from it on the parts flowing on ([`ew_derive::PartFlow`]) over the pages of the parts from it, then onto new
/// pages, numbered as a card's further pages are ([`ew_derive::free_folios_after`]). The first at fault is the first that does
/// not fit where it stands or stands on a page an earlier part has, or the first part where it does not begin at 1,
/// from which the parts then flow from 1. The page after which the section has no free number for the new pages where
/// it has none.
fn continue_drawing(q: &Q, d: Id<Device>) -> Result<serde_json::Value, Id<ew_schema::Page>> {
    let parts = ew_derive::drawn_parts(q, d);
    let Some(first) = parts.first() else {
        return Ok(serde_json::json!({"terminal": d.to_string(), "parts": []}));
    };
    let Some(flow) = ew_derive::PartFlow::of(q, d) else {
        return Err(first.page);
    };
    let at = |p: &ew_derive::TerminalPart| q.reps().get(p.rep).map(|r| (p.page, r.pos));
    let mut seen = BTreeSet::new();
    let fault = parts
        .iter()
        .position(|p| {
            let fits =
                at(p).is_some_and(|place| flow.fit(q, Some(place), p.page, p.cells.start) >= p.cells.len());
            // The first part begins at position 1: one that begins later is at fault, and the drawing flows from 1.
            (p.rep == first.rep && p.cells.start != 0) || !seen.insert(p.page) || !fits
        })
        .unwrap_or(parts.len());
    let mut used: BTreeSet<Id<ew_schema::Page>> = parts[..fault].iter().map(|p| p.page).collect();
    let mut drawn: Vec<(usize, Option<Id<ew_schema::Page>>)> = parts[..fault]
        .iter()
        .map(|p| (p.cells.start, Some(p.page)))
        .collect();
    if let Some(from) = parts.get(fault) {
        let places: Vec<_> = parts[fault..]
            .iter()
            .filter(|p| used.insert(p.page))
            .filter_map(at)
            .collect();
        let like = places.last().map_or(from.page, |(page, _)| *page);
        let start = parts[..fault].last().map_or(0, |p| p.cells.end);
        drawn.extend(
            flow.flow(q, start, &places, like)
                .into_iter()
                .map(|(cell, place)| (cell, place.map(|(page, _)| page))),
        );
    }
    let new = drawn.iter().filter(|(_, page)| page.is_none()).count();
    let last = drawn
        .iter()
        .rev()
        .find_map(|(_, page)| *page)
        .unwrap_or(first.page);
    // The new pages' numbers, found here on the whole page order (its generated pages as well, which the command's
    // own model does not page), as the window finds a card's.
    let mut numbers = ew_derive::free_folios_after(q, last, new)
        .ok_or(last)?
        .into_iter();
    let parts: Vec<serde_json::Value> = drawn
        .into_iter()
        .map(|(cell, page)| match page {
            Some(page) => serde_json::json!({"first": cell + 1, "page": page.to_string()}),
            None => serde_json::json!({"first": cell + 1, "number": numbers.next()}),
        })
        .collect();
    Ok(serde_json::json!({"terminal": d.to_string(), "parts": parts}))
}
