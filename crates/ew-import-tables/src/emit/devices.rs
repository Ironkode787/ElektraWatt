// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Devices, terminals, functions and representations (doc 07 §9.1).

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_interop_api::TablesSay;
use ew_schema::{
    BoxCp, BoxSpec, Cable, CpOverride, Device, DeviceAspects, DeviceKind, DeviceState, Dir4, FnRole,
    FrozenTag, Function, FunctionKind, IpDirection, IpSpec, KeyedList, LabelMode, LengthSource, PartRef,
    PartUse, PlcModule, PlcStation, Record, Representation, Side, SlotOverride, Strip, TagPrint, TagScheme,
    TagSign, TagSpec, Terminal, TerminalGroup, pair_template_cps, starter,
};
use ew_units::{Dec3, Grid, Nm, Orient2, Pt2};

use super::plc::STATION_ROLES;
use super::project::structure_assignment;
use super::{
    CpInfo, Cx, DeviceInfo, Fate, FnInfo, PlaceError, cell_point, dec3_mm_to_nm, fresh, grid_index,
    parent_fates, parse_cell, place,
};
use crate::ids::{record_id, source_ref};
use crate::table::{Rd, Row, Table, parse_dec3, parse_ident, parse_uint};

const STATES: &[(&str, DeviceState)] = &[
    ("used", DeviceState::Used),
    ("spare", DeviceState::Spare),
    ("reserved", DeviceState::Reserved),
    ("not_fitted", DeviceState::NotFitted),
];

const KINDS: &[(&str, DeviceKind)] = &[
    ("psu", DeviceKind::Psu),
    ("blanking_plate", DeviceKind::BlankingPlate),
];

const SIDES: &[(&str, Side)] = &[("side1", Side::Side1), ("side2", Side::Side2)];

/// `parts` cells: `<part>` or `<part>*<qty>`; the part uses and their `parts` keys, in cell order.
fn part_uses(cx: &Cx<'_>, r: &mut Rd<'_>) -> (Vec<PartUse>, Vec<String>) {
    let mut out = Vec::new();
    let mut keys = Vec::new();
    for item in r.list("parts") {
        let (key, qty) = match item.rsplit_once('*') {
            Some((k, q)) => match parse_dec3("parts", q) {
                Ok(q) => (k, q),
                Err(e) => {
                    r.fail(e);
                    continue;
                }
            },
            None => (item, Dec3(1_000)),
        };
        match cx.parts.get(key) {
            Some(p) => {
                out.push(PartUse {
                    part: PartRef::new(p.id),
                    qty,
                    added: None,
                    extra: Default::default(),
                });
                keys.push(key.to_owned());
            }
            None => r.fail(TablesSay::unknown_in(ew_interop_api::Thing::PART, key, "parts")),
        }
    }
    (out, keys)
}

fn tag_scheme(r: &mut Rd<'_>) -> TagScheme {
    match r.text("scheme") {
        None | Some("default") => TagScheme::Default,
        Some("child") => TagScheme::Child,
        Some(s) => match s.strip_prefix("named:").map(|n| parse_ident("scheme", n)) {
            Some(Ok(name)) => TagScheme::Named(name),
            _ => {
                r.fail(TablesSay::SchemeInvalid {
                    value: ew_interop_api::Datum::from_file(s),
                });
                TagScheme::Default
            }
        },
    }
}

/// `strip_groups` cells: `<from>-<to>:<caption>` items.
fn strip_groups(r: &mut Rd<'_>) -> Vec<TerminalGroup> {
    let mut out = Vec::new();
    for item in r.list("strip_groups") {
        let parsed = item.split_once(':').and_then(|(range, label)| {
            let (a, b) = range.split_once('-')?;
            let (a, b) = (a.parse::<u32>().ok()?, b.parse::<u32>().ok()?);
            (a <= b && !label.is_empty()).then_some((a, b, label))
        });
        match parsed {
            Some((from_seq, to_seq, label)) => out.push(TerminalGroup {
                from_seq,
                to_seq,
                label: ew_mltext::MlText::neutral(label),
                extra: Default::default(),
            }),
            None => r.fail(TablesSay::StripGroupBad {
                value: ew_interop_api::Datum::from_file(item),
            }),
        }
    }
    out
}

/// `devices.csv` → `device` (strips and cables with their aspects). Parents are resolved once every key is
/// known; parent cycles are refused (EW-INV-009).
pub(crate) fn emit_devices(cx: &mut Cx<'_>, table: Option<&Table>) {
    let Some(table) = table else { return };
    let mut pending: Vec<(Row<'_>, Option<String>, Device)> = Vec::new();
    for row in table.rows() {
        if !fresh(&mut cx.findings, row, &cx.devices) {
            continue;
        }
        let mut r = row.reader();
        let letter = r.req_ident("letter");
        let counter = r.uint::<u32>("counter");
        let scheme = tag_scheme(&mut r);
        let frozen = r.ident("frozen");
        let sign = r
            .choice(
                "frozen_sign",
                &[("hidden", TagSign::Hidden), ("shown", TagSign::Shown)],
            )
            .unwrap_or_default();
        let parent = r.text("parent").map(str::to_owned);
        let position = r.uint::<u32>("position");
        let structure = structure_assignment(cx, &mut r);
        let kind = r.choice("kind", KINDS);
        let (parts, part_keys) = part_uses(cx, &mut r);
        let function_text = r.mltext("function_text");
        let process_tag = r.ident("process_tag");
        let tech_data = r.tech_data("tech_data");
        let state = r.choice("state", STATES).unwrap_or_default();
        let is_strip = ["strip_label_mode", "strip_groups", "strip_field_side"]
            .iter()
            .any(|c| r.text(c).is_some());
        let strip = is_strip.then(|| Strip {
            label_mode: r
                .choice(
                    "strip_label_mode",
                    &[
                        ("designation", LabelMode::Designation),
                        ("function_text", LabelMode::FunctionText),
                    ],
                )
                .unwrap_or_default(),
            designation_scheme: None,
            accessories: Vec::new(),
            tag_print: TagPrint::PerSegment,
            groups: strip_groups(&mut r),
            field_side: r.choice("strip_field_side", SIDES).unwrap_or(Side::Side2),
            extra: Default::default(),
        });
        let cable = r.flag("cable").then(|| {
            let length = match r.text("cable_length") {
                None | Some("missing") => LengthSource::Missing,
                Some("from_part") => LengthSource::FromPart,
                Some(s) => match parse_dec3("cable_length", s).ok().and_then(dec3_mm_to_nm) {
                    Some(nm) if nm.0 > 0 => LengthSource::Manual(nm),
                    _ => {
                        r.fail(TablesSay::CableLengthBad {
                            value: ew_interop_api::Datum::from_file(s),
                        });
                        LengthSource::Missing
                    }
                },
            };
            Cable {
                length,
                ..Cable::default()
            }
        });
        if strip.is_some() && cable.is_some() {
            r.fail(TablesSay::StripAndCable);
        }
        let plc_station = r.text("plc_station");
        let plc_role = r.choice("plc_role", STATION_ROLES);
        let plc_order = r.uint::<u32>("plc_order");
        let plc_module = r.flag("plc_module");
        if plc_station.is_none() {
            for column in ["plc_role", "plc_order"] {
                if r.text(column).is_some() {
                    r.fail(TablesSay::ColumnNeeds {
                        column: ew_interop_api::Datum::from_file(column),
                        other: ew_interop_api::Datum::from_file("plc_station"),
                    });
                }
            }
        } else if plc_role.is_none() {
            r.fail(TablesSay::ColumnRequiredWith {
                column: ew_interop_api::Datum::from_file("plc_role"),
                other: ew_interop_api::Datum::from_file("plc_station"),
            });
        }
        if let Err(e) = r.finish() {
            cx.malformed(row, e);
            continue;
        }
        let station = match plc_station {
            None => None,
            Some(key) => match cx.plc_projects.get(key) {
                Some(id) => Some(*id),
                None => {
                    cx.unresolved(
                        row,
                        TablesSay::unknown_in(
                            ew_interop_api::Thing::CONFIGURATION_PROJECT,
                            key,
                            "plc_station",
                        ),
                    );
                    continue;
                }
            },
        };
        let Some(letter) = letter else { continue };
        let id = record_id::<Device>("devices", row.key());
        cx.devices.insert(
            row.key().to_owned(),
            DeviceInfo {
                id,
                strip_field_side: strip.as_ref().map(|s| s.field_side.clone()),
                cable: cable.is_some(),
                terminal: false,
                parts: part_keys,
            },
        );
        let device = Device {
            id,
            v: 1,
            tag: TagSpec {
                letter,
                counter,
                scheme,
                frozen: frozen.map(|text| FrozenTag {
                    text,
                    sign,
                    extra: Default::default(),
                }),
                extra: Default::default(),
            },
            kind,
            parent: None,
            position,
            structure,
            parts,
            accessory_choices: Vec::new(),
            function_text,
            process_tag,
            tech_data,
            state,
            source_ref: Some(source_ref("devices", row.key())),
            aspects: DeviceAspects {
                strip,
                terminal: None,
                cable,
                assembly: None,
                plc_station: station.zip(plc_role).map(|(config_project, role)| PlcStation {
                    config_project,
                    role,
                    order: plc_order,
                    firmware: None,
                    extra: Default::default(),
                }),
                plc_module: plc_module.then(PlcModule::default),
                valve_terminal: None,
            },
            gland: None,
            duty: None,
            extra: Default::default(),
        };
        pending.push((row, parent, device));
    }

    // Parents: resolve, then refuse cycles (EW-INV-009) and drop the children of dropped devices, in one
    // linear walk (doc 14 §11: hostile chains must not cost O(N²)).
    let index: BTreeMap<&str, usize> = pending
        .iter()
        .enumerate()
        .map(|(i, (row, _, _))| (row.key(), i))
        .collect();
    let mut parents: Vec<Option<usize>> = vec![None; pending.len()];
    let mut pre = vec![false; pending.len()];
    for (i, (row, parent, _)) in pending.iter().enumerate() {
        if let Some(p) = parent {
            match index.get(p.as_str()) {
                Some(j) => parents[i] = Some(*j),
                None => {
                    cx.unresolved(*row, TablesSay::unknown(ew_interop_api::Thing::Parent, p));
                    pre[i] = true;
                }
            }
        }
    }
    let fates = parent_fates(&parents, &pre);
    let rows: Vec<Row<'_>> = pending.iter().map(|(row, _, _)| *row).collect();
    cx.report_fates(&rows, &fates, ew_interop_api::TableRows::Devices);
    let ids: Vec<Id<Device>> = pending.iter().map(|(_, _, d)| d.id).collect();
    for (i, (row, _, mut device)) in pending.into_iter().enumerate() {
        if fates[i] != Fate::Kept {
            cx.devices.remove(row.key());
            continue;
        }
        device.parent = parents[i].map(|j| ids[j]);
        cx.records.push(Record::Device(device));
    }
}

/// `terminals.csv` → `device` with the terminal aspect. The key must be `<strip>:<designation>`.
pub(crate) fn emit_terminals(cx: &mut Cx<'_>, table: Option<&Table>) {
    let Some(table) = table else { return };
    for row in table.rows() {
        if !fresh(&mut cx.findings, row, &cx.devices) {
            continue;
        }
        let mut r = row.reader();
        let strip = r.req("strip").map(str::to_owned);
        let seq = r.req_uint::<u32>("seq");
        let designation = r.req_ident("designation");
        let function_text = r.mltext("function_text");
        let (parts, part_keys) = part_uses(cx, &mut r);
        let state = r.choice("state", STATES).unwrap_or_default();
        let rail_bonded = r.flag("rail_bonded");
        let structure = structure_assignment(cx, &mut r);
        if let (Some(s), Some(d)) = (&strip, &designation)
            && row.key() != format!("{s}:{d}")
        {
            r.fail(TablesSay::KeyMustBe {
                key: ew_interop_api::Datum::from_file(format!("{s}:{d}")),
            });
        }
        if let Err(e) = r.finish() {
            cx.malformed(row, e);
            continue;
        }
        let (Some(strip), Some(seq), Some(designation)) = (strip, seq, designation) else {
            continue;
        };
        let Some(strip_id) = cx
            .devices
            .get(&strip)
            .filter(|d| d.strip_field_side.is_some())
            .map(|d| d.id)
        else {
            cx.unresolved(
                row,
                TablesSay::NotStrip {
                    value: ew_interop_api::Datum::from_file(strip),
                },
            );
            continue;
        };
        let id = record_id::<Device>("terminals", row.key());
        cx.devices.insert(
            row.key().to_owned(),
            DeviceInfo {
                id,
                strip_field_side: None,
                cable: false,
                terminal: true,
                parts: part_keys,
            },
        );
        cx.records.push(Record::Device(Device {
            id,
            v: 1,
            tag: TagSpec::new("X".parse().expect("a valid identifier"), None),
            kind: Some(DeviceKind::Terminal),
            parent: None,
            position: None,
            structure,
            parts,
            accessory_choices: Vec::new(),
            function_text,
            process_tag: None,
            tech_data: KeyedList::default(),
            state,
            source_ref: Some(source_ref("terminals", row.key())),
            aspects: DeviceAspects {
                strip: None,
                terminal: Some(Terminal {
                    strip: strip_id,
                    seq,
                    designation,
                    levels: Vec::new(),
                    rail_bonded,
                    extra: Default::default(),
                }),
                cable: None,
                assembly: None,
                plc_station: None,
                plc_module: None,
                valve_terminal: None,
            },
            gland: None,
            duty: None,
            extra: Default::default(),
        }));
    }
}

/// The template-origin rule (doc 03 §7 "CP instantiation", README "CP and endpoint notation"): the first part
/// use of `device` (in `Device.parts` order) whose part template declares a function with FnDef `fndef` and the
/// role `role` (`TemplateFn.main` ⇔ `FnRole::Main`), first matching template entry in `n` order; its part key
/// and template position: the origin the `part` and `template` columns state. The CPs follow the entry `ew-derive`
/// reads for a function without `template_entry` (see [`function_cps`]).
fn template_origin<'c>(
    cx: &'c Cx<'_>,
    device: Option<&str>,
    fndef: &str,
    role: &FnRole,
) -> Option<(&'c str, usize, &'c super::PartInfo, &'c super::TemplateInfo)> {
    let main = *role == FnRole::Main;
    cx.devices.get(device?)?.parts.iter().find_map(|key| {
        let part = cx.parts.get(key)?;
        let (n, t) = part
            .templates
            .iter()
            .enumerate()
            .find(|(_, t)| t.fndef == fndef && t.main == main)?;
        Some((key.as_str(), n, part, t))
    })
}

/// The CP list of a function row, in CP index order:
///
/// 1. **template origin**: the first template entry naming the FnDef, whatever its role, in part-use order (the
///    entry `ew-derive` reads for a function without `template_entry`; a row with `part` and `template` records it), its
///    pattern entries paired with the FnDef's CPs by `ew_schema::pair_template_cps`, the rule `ew-derive`'s
///    `function_cps` applies: by position, with the FnDef CP indices, when the entry names as many pattern entries
///    as the FnDef has CPs; else each with its pattern index;
/// 2. a **black box**: every entry of the first part use whose part has a CP pattern, with its pattern index;
/// 3. otherwise the FnDef's CPs.
///
/// The optional `part` and `template` columns state the expected origin: the row is malformed (EW-IMP-002) when
/// the rule does not select exactly that part and template position.
fn function_cps(
    cx: &Cx<'_>,
    r: &mut Rd<'_>,
    fndef: &str,
    device: Option<&str>,
    role: &FnRole,
    black_box: bool,
) -> Vec<CpInfo> {
    let named = r.text("part");
    let template = r.uint::<usize>("template");
    let origin = template_origin(cx, device, fndef, role);
    if let Some(part) = named {
        let n = template.unwrap_or(0);
        if !cx.parts.contains_key(part) {
            r.fail(TablesSay::unknown_in(ew_interop_api::Thing::PART, part, "part"));
        } else if origin.is_none_or(|(k, m, _, _)| k != part || m != n) {
            let role = if *role == FnRole::Main {
                ew_interop_api::Role::Main
            } else {
                ew_interop_api::Role::Aux
            };
            r.fail(TablesSay::TemplateOrigin {
                part: ew_interop_api::Datum::from_file(part),
                template: n.into(),
                fndef: ew_interop_api::Datum::from_file(fndef),
                role,
            });
        }
    } else if template.is_some() {
        r.fail(TablesSay::ColumnNeeds {
            column: ew_interop_api::Datum::from_file("template"),
            other: ew_interop_api::Datum::from_file("part"),
        });
    }
    // The CPs follow the entry `ew-derive` reads for a function without `template_entry`
    // (`ew_schema::template_entry_of`): the first entry naming the FnDef, whatever its role, in part-use order.
    let entry = device
        .and_then(|d| cx.devices.get(d))
        .into_iter()
        .flat_map(|d| d.parts.iter())
        .filter_map(|k| cx.parts.get(k))
        .find_map(|p| p.templates.iter().find(|t| t.fndef == fndef).map(|t| (p, t)));
    if let Some((part, t)) = entry {
        let pattern: Vec<u16> = part.pattern.keys().copied().collect();
        let def = cx.lib.fndef(fndef).map(|c| &c.item);
        let cps: Vec<CpInfo> = pair_template_cps(&t.cps, &pattern, def)
            .into_iter()
            .filter_map(|c| {
                part.pattern.get(&c.pattern).map(|p| CpInfo {
                    idx: c.idx,
                    ..p.clone()
                })
            })
            .collect();
        // a template naming no pattern CP (a part without a pattern) gives the FnDef's CPs, as in `ew-derive`
        if !cps.is_empty() {
            return cps;
        }
    }
    if black_box
        && let Some(part) = device
            .and_then(|d| cx.devices.get(d))
            .into_iter()
            .flat_map(|d| d.parts.iter())
            .filter_map(|k| cx.parts.get(k))
            .find(|p| !p.pattern.is_empty())
    {
        return part.pattern.values().cloned().collect();
    }
    match cx.lib.fndef(fndef) {
        Some(c) => c
            .item
            .cps
            .as_slice()
            .iter()
            .map(|d| CpInfo {
                idx: d.idx,
                designation: d.designation.clone(),
                side: d.side.clone(),
                clamp: d.clamp.clone(),
            })
            .collect(),
        None => Vec::new(),
    }
}

/// `functions.csv` → `function`. A device that ends with functions but no main function loses them
/// (EW-INV-002); an interruption point has no device (EW-INV-003).
pub(crate) fn emit_functions(cx: &mut Cx<'_>, table: Option<&Table>) {
    let Some(table) = table else { return };
    let mut pending: Vec<(Row<'_>, Function, FnInfo)> = Vec::new();
    let mut mains: BTreeSet<String> = BTreeSet::new();
    let mut seen = BTreeMap::<String, ()>::new();
    for row in table.rows() {
        if !fresh(&mut cx.findings, row, &seen) {
            continue;
        }
        let mut r = row.reader();
        let fndef = r.req("fndef").map(str::to_owned);
        let device = r.text("device").map(str::to_owned);
        let role = r
            .choice("role", &[("main", FnRole::Main), ("aux", FnRole::Aux)])
            .unwrap_or_default();
        let kind_name = r
            .choice("kind", &[("normal", 0u8), ("black_box", 1), ("ip", 2)])
            .unwrap_or(0);
        let mut kind = match kind_name {
            1 => FunctionKind::BlackBox,
            _ => FunctionKind::Normal,
        };
        if kind_name == 2 {
            let name = r.req_ident("ip_name");
            let direction = r.req_choice(
                "ip_direction",
                &[
                    ("source", IpDirection::Source),
                    ("target", IpDirection::Target),
                    ("undirected", IpDirection::Undirected),
                ],
            );
            let external = match r.text("ip_external") {
                None => None,
                Some(k) => match cx.external_refs.get(k) {
                    Some(id) => Some(*id),
                    None => {
                        r.fail(TablesSay::unknown_in(
                            ew_interop_api::Thing::EXTERNAL_REFERENCE,
                            k,
                            "ip_external",
                        ));
                        None
                    }
                },
            };
            if device.is_some() {
                r.fail(TablesSay::InterruptionPointHasNoDevice);
            }
            if let (Some(name), Some(direction)) = (name, direction) {
                kind = FunctionKind::Ip(IpSpec {
                    name,
                    direction,
                    star_source: false,
                    sort: None,
                    external,
                    group: None,
                    extra: Default::default(),
                });
            }
        } else if device.is_none() {
            r.fail(TablesSay::DeviceEmpty);
        }
        let black_box = kind_name == 1;
        let cps = fndef
            .as_deref()
            .map(|f| function_cps(cx, &mut r, f, device.as_deref(), &role, black_box))
            .unwrap_or_default();
        // The template entry a row states (`part` and `template`, checked above) is stored
        let template_entry = r.text("part").and(r.uint::<u16>("template"));
        let mut overrides = Vec::new();
        for item in r.list("cp_aliases") {
            let Some((d, alias)) = item.split_once('=') else {
                r.fail(TablesSay::CpAliasBad {
                    value: ew_interop_api::Datum::from_file(item),
                });
                continue;
            };
            let hits: Vec<&CpInfo> = cps.iter().filter(|c| c.designation.as_str() == d).collect();
            match (hits.as_slice(), parse_ident("cp_aliases", alias)) {
                ([cp], Ok(alias)) => overrides.push(CpOverride {
                    idx: cp.idx,
                    designation: None,
                    alias: Some(alias),
                    description: None,
                    unused: false,
                    closure: None,
                    by_program: false,
                    extra: Default::default(),
                }),
                _ => r.fail(TablesSay::CpAliasNoSingleCp {
                    value: ew_interop_api::Datum::from_file(item),
                }),
            }
        }
        if let Err(e) = r.finish() {
            cx.malformed(row, e);
            continue;
        }
        let Some(fndef) = fndef else { continue };
        let ip = matches!(kind, FunctionKind::Ip(_));
        let ip_target = match &kind {
            FunctionKind::Ip(spec) => match spec.direction {
                IpDirection::Source => Some(false),
                IpDirection::Target => Some(true),
                _ => None,
            },
            _ => None,
        };
        if kind_name == 2 && !ip {
            continue;
        }
        let Some(def) = cx.fndef_id(&fndef) else {
            cx.unresolved(row, TablesSay::unknown(ew_interop_api::Thing::FNDEF, fndef));
            continue;
        };
        let device_id = match &device {
            None => None,
            Some(d) => match cx.devices.get(d) {
                Some(info) => Some(info.id),
                None => {
                    cx.unresolved(row, TablesSay::unknown(ew_interop_api::Thing::DEVICE, d));
                    continue;
                }
            },
        };
        if let Some(d) = &device
            && role == FnRole::Main
            && !mains.insert(d.clone())
        {
            cx.malformed(
                row,
                TablesSay::MainFunctionRepeats {
                    device: ew_interop_api::Datum::from_file(d),
                },
            );
            continue;
        }
        let Ok(cp_overrides) = KeyedList::from_vec(overrides) else {
            cx.malformed(row, TablesSay::CpAliasRepeats);
            continue;
        };
        seen.insert(row.key().to_owned(), ());
        let id = record_id::<Function>("functions", row.key());
        pending.push((
            row,
            Function {
                id,
                v: 1,
                device: device_id,
                def,
                role,
                kind,
                cp_overrides,
                source_ref: Some(source_ref("functions", row.key())),
                template_entry,
                bus_port: None,
                added: None,
                extra: Default::default(),
            },
            FnInfo {
                id,
                device,
                cps,
                ip,
                ip_target,
                black_box,
            },
        ));
    }
    for (row, function, info) in pending {
        if let Some(d) = &info.device
            && !mains.contains(d)
        {
            cx.unresolved(
                row,
                TablesSay::NoMainFunction {
                    device: ew_interop_api::Datum::from_file(d),
                },
            );
            continue;
        }
        if let Some(d) = &info.device {
            cx.device_functions
                .entry(d.clone())
                .or_default()
                .push(row.key().to_owned());
        }
        cx.functions.insert(row.key().to_owned(), info);
        cx.records.push(Record::Function(function));
    }
}

/// The black box of a representation drawing one black-box function, from the function's CP pattern (doc 07
/// §4.2: black boxes take all CPs from the part pattern and lay them out on the outline in pattern order).
///
/// Rule. A box is emitted when the representation draws exactly one function, that function was emitted with
/// `kind = black_box` and its CP list is non-empty (the caller checks this; otherwise `box_` is `None`).
/// With `cps` in CP-index order, `n = cps.len()` and `n_top = n / 2` (floor), the first `n_top` CPs are the top
/// row and the rest the bottom row; `k = max(n_top, n − n_top, 5)`. The box is `2k` grid steps wide and 6 high,
/// the grid being the page grid. All coordinates are step points `(i, j)` relative to the representation,
/// converted to nm so that `pos + offset` is exactly the page-grid point `(kx + i, ky + j)`, `kx`/`ky` being
/// the grid indices of `pos` (a QET grid rounds every absolute point, so offsets must not be `grid.at(i)`).
/// Top CP number `t` sits at `(1 + 2t, 0)` leaving upwards, bottom CP number `b` at `(1 + 2b, 6)` leaving
/// downwards; `BoxCp.idx` is the CP index. The outline is `(0,0), (2k,0), (2k,6), (0,6)`; `inner` is empty.
///
/// `None` when `pos` is not a grid point or a coordinate overflows (the caller reports the row).
fn black_box_geometry(grid: Grid, pos: Pt2, cps: &[CpInfo]) -> Option<BoxSpec> {
    let (kx, ky) = (grid_index(grid, pos.x)?, grid_index(grid, pos.y)?);
    let step = |i: i64, j: i64| -> Option<Pt2> {
        Some(Pt2::new(
            Nm(grid.at(kx.checked_add(i)?)?.0.checked_sub(pos.x.0)?),
            Nm(grid.at(ky.checked_add(j)?)?.0.checked_sub(pos.y.0)?),
        ))
    };
    let n = cps.len();
    let n_top = n / 2;
    let k = i64::try_from(n_top.max(n - n_top).max(5)).ok()?;
    let mut box_cps = Vec::with_capacity(n);
    for (i, cp) in cps.iter().enumerate() {
        let (row, j, dir) = if i < n_top {
            (i, 0, Dir4::Up)
        } else {
            (i - n_top, 6, Dir4::Down)
        };
        box_cps.push(BoxCp {
            idx: cp.idx,
            pos: step(1 + 2 * i64::try_from(row).ok()?, j)?,
            dir,
            name: None,
            extra: Default::default(),
        });
    }
    Some(BoxSpec {
        outline: vec![step(0, 0)?, step(2 * k, 0)?, step(2 * k, 6)?, step(0, 6)?],
        cps: box_cps,
        inner: Vec::new(),
        slots: None,
        extra: Default::default(),
    })
}

/// The `slot_pos` cell of a `representations.csv` row: `;`-separated `<slot> <x> <y>`, a text slot of the
/// symbol by index and its moved position in symbol coordinates, in QET px.
fn slot_pos(r: &mut Rd<'_>) -> Vec<(u16, Pt2)> {
    let mut out = Vec::new();
    for item in r.list("slot_pos") {
        let px = |v: &str| -> Result<Nm, TablesSay> {
            let n: i64 = v.parse().map_err(|_| TablesSay::RoutePxBad {
                value: ew_interop_api::Datum::from_file(v),
            })?;
            Grid::QET_1PX.at(n).ok_or_else(|| TablesSay::CellOutOfRange {
                column: ew_interop_api::Datum::from_file("slot_pos"),
                value: ew_interop_api::Datum::from_file(v),
            })
        };
        let parsed = match item.split(' ').collect::<Vec<_>>().as_slice() {
            [slot, x, y] => {
                parse_uint::<u16>("slot_pos", slot).and_then(|slot| Ok((slot, Pt2::new(px(x)?, px(y)?))))
            }
            _ => Err(TablesSay::SlotPosBad {
                value: ew_interop_api::Datum::from_file(item),
            }),
        };
        match parsed {
            Ok(p) => out.push(p),
            Err(e) => r.fail(e),
        }
    }
    out
}

/// `representations.csv` → `representation`. Each interruption point keeps exactly one representation
/// (EW-INV-013): a second one is dropped, and a point without one is dropped with its function.
pub(crate) fn emit_representations(cx: &mut Cx<'_>, table: Option<&Table>) {
    let mut ip_reps: BTreeSet<String> = BTreeSet::new();
    let mut seen = BTreeMap::<String, ()>::new();
    for row in table.into_iter().flat_map(Table::rows) {
        if !fresh(&mut cx.findings, row, &seen) {
            continue;
        }
        let mut r = row.reader();
        let functions: Vec<String> = r.list("functions").into_iter().map(str::to_owned).collect();
        let page = r.req("page").map(str::to_owned);
        let symbol = r.req("symbol").map(str::to_owned);
        let cell = r.req("cell").and_then(|c| match parse_cell(c) {
            Ok(c) => Some(c),
            Err(e) => {
                r.fail(e);
                None
            }
        });
        let dx = r.int("dx").unwrap_or(0);
        let dy = r.int("dy").unwrap_or(0);
        let arrangement = r.ident("arrangement");
        // The orientation's letter, A to H (doc 06's variant keys); empty for A.
        let orient = match r.text("orient") {
            None => Orient2::R0,
            Some(l) => match "ABCDEFGH".find(l).filter(|_| l.len() == 1) {
                Some(k) => Orient2::ALL[k],
                None => {
                    r.fail(TablesSay::OrientBad {
                        value: ew_interop_api::Datum::from_file(l),
                    });
                    Orient2::R0
                }
            },
        };
        let slot_pos = slot_pos(&mut r);
        if functions.is_empty() {
            r.fail(TablesSay::CellEmpty {
                column: ew_interop_api::Datum::from_file("functions"),
            });
        }
        if let Err(e) = r.finish() {
            cx.malformed(row, e);
            continue;
        }
        let (Some(page), Some(symbol), Some(cell)) = (page, symbol, cell) else {
            continue;
        };
        let mut ids = Vec::new();
        let mut owner: Option<Option<String>> = None;
        let mut problem = None;
        let mut ip_fn = None;
        for f in &functions {
            match cx.functions.get(f) {
                None => problem = Some(TablesSay::unknown(ew_interop_api::Thing::FUNCTION, f)),
                Some(info) => {
                    if info.ip {
                        if functions.len() > 1 {
                            problem = Some(TablesSay::InterruptionPointDrawnAlone);
                        }
                        ip_fn = Some(f.clone());
                    }
                    match &owner {
                        None => owner = Some(info.device.clone()),
                        Some(o) if *o != info.device => {
                            problem = Some(TablesSay::FunctionsOfDifferentDevices);
                        }
                        Some(_) => {}
                    }
                    ids.push(info.id);
                }
            }
        }
        if let Some(p) = problem {
            cx.unresolved(row, p);
            continue;
        }
        if let Some(f) = &ip_fn
            && ip_reps.contains(f)
        {
            cx.malformed(
                row,
                TablesSay::InterruptionPointDrawnTwice {
                    value: ew_interop_api::Datum::from_file(f),
                },
            );
            continue;
        }
        // The CPs of a drawn black box (rule of `black_box_geometry`): exactly one function, of kind
        // `black_box`, with a CP pattern.
        let box_cps: Option<Vec<CpInfo>> = match functions.as_slice() {
            [f] => cx
                .functions
                .get(f)
                .filter(|i| i.black_box && !i.cps.is_empty())
                .map(|i| i.cps.clone()),
            _ => None,
        };
        let Some(page_info) = cx.pages.get(&page).copied() else {
            cx.unresolved(row, TablesSay::unknown(ew_interop_api::Thing::PAGE, page));
            continue;
        };
        let Some(sym) = cx.lib.symbol(&symbol) else {
            cx.unresolved(row, TablesSay::unknown(ew_interop_api::Thing::SYMBOL, symbol));
            continue;
        };
        // EW's arrow forms are their direction's (`ew.gen.ip` the source's outgoing arrow,
        // `ew.gen.ip-target` the target's incoming one, each with its `@qet10` edition).
        let target_form = match symbol.split('@').next() {
            Some(starter::GEN_IP) => Some(false),
            Some(starter::GEN_IP_TARGET) => Some(true),
            _ => None,
        };
        let wants = ip_fn
            .as_ref()
            .and_then(|f| cx.functions.get(f))
            .and_then(|i| i.ip_target);
        if let (Some(form), Some(wants)) = (target_form, wants)
            && form != wants
        {
            let (direction, arrow) = if wants {
                (ew_interop_api::Direction::Target, ew_interop_api::Arrow::Incoming)
            } else {
                (ew_interop_api::Direction::Source, ew_interop_api::Arrow::Outgoing)
            };
            cx.malformed(
                row,
                TablesSay::InterruptionPointWrongArrow {
                    direction,
                    arrow,
                    symbol: ew_interop_api::Datum::from_file(&symbol),
                },
            );
            continue;
        }
        // The anchor of the symbol's policy, exactly as `rep_anchor_cell` derives it (FR-SYM-010, D-14): the
        // cell column names where the anchor lands, not the symbol origin.
        let (sym_id, rep_type) = (sym.id, sym.item.rep_type.clone());
        if let Some(name) = &arrangement
            && !sym.item.arrangements.iter().any(|a| a.name == *name)
        {
            cx.malformed(
                row,
                TablesSay::SymbolNoArrangement {
                    symbol: ew_interop_api::Datum::from_file(&symbol),
                    arrangement: ew_interop_api::Datum::from_file(name.as_str()),
                },
            );
            continue;
        }
        let mut text_slots = KeyedList::default();
        let mut slot_problem = None;
        for (slot, pos) in slot_pos {
            if usize::from(slot) >= sym.item.text_slots.len() {
                slot_problem = Some(TablesSay::SymbolNoTextSlot {
                    symbol: ew_interop_api::Datum::from_file(&symbol),
                    slot: slot.into(),
                });
            } else if text_slots
                .insert(SlotOverride {
                    slot,
                    pos: Some(pos),
                    angle: None,
                    visible: None,
                    by_program: false,
                    extra: Default::default(),
                })
                .is_some()
            {
                slot_problem = Some(TablesSay::SlotMovedTwice { slot: slot.into() });
            }
        }
        if let Some(p) = slot_problem {
            cx.malformed(row, p);
            continue;
        }
        let sym_cps: Vec<(u16, Pt2)> = sym
            .item
            .cps
            .as_slice()
            .iter()
            .map(|c| (c.fn_cp, orient.apply(c.pos)))
            .collect();
        let placed = sym
            .item
            .anchor_point()
            .map(|a| orient.apply(a))
            .zip(cell_point(cell, dx, dy))
            .ok_or(PlaceError::OutOfRange)
            .and_then(|(anchor, target)| place(page_info.grid, target, anchor));
        let pos = match placed {
            Ok(pos) => pos,
            Err(e) => {
                cx.malformed(row, e.say());
                continue;
            }
        };
        let box_ = match &box_cps {
            None => None,
            Some(cps) => match black_box_geometry(page_info.grid, pos, cps) {
                Some(b) => Some(b),
                None => {
                    cx.malformed(row, TablesSay::BlackBoxOffGrid);
                    continue;
                }
            },
        };
        cx.used_lib.insert(symbol);
        if let Some(f) = ip_fn {
            ip_reps.insert(f);
        }
        seen.insert(row.key().to_owned(), ());
        let rep_id = record_id("representations", row.key());
        // where the symbol, else its black box, draws the CPs of its first function
        // (`ew_derive::rep_cp_end` without a pin map)
        let drawn: Vec<(u16, Pt2)> = match &box_ {
            Some(b) if sym_cps.is_empty() => b.cps.iter().map(|c| (c.idx, c.pos)).collect(),
            _ => sym_cps,
        };
        for (idx, local) in &drawn {
            // On the grid's own number where it lies within 1 nm of a grid position, as the page draws it.
            let Some(point) = pos.checked_add(*local).map(|p| page_info.grid.settle_point(p)) else {
                continue;
            };
            let slot = cx
                .cp_points
                .entry((ids[0], *idx, page_info.id))
                .or_insert((rep_id, point));
            if rep_id < slot.0 {
                *slot = (rep_id, point);
            }
        }
        cx.records.push(Record::Representation(Representation {
            id: rep_id,
            v: 1,
            functions: ids,
            page: page_info.id,
            symbol: sym_id,
            variant: 0,
            pos,
            orient,
            rep_type,
            pin_map: KeyedList::default(),
            text_slots,
            arrangement,
            anchor: None,
            box_,
            source_ref: Some(source_ref("representations", row.key())),
            locked: false,
            kept_texts: Default::default(),
            extra: Default::default(),
        }));
    }
    // Interruption points without a representation: reported in key order, then removed with one pass over
    // the records (doc 14 §11: no O(N²) clean-up).
    let orphans: Vec<(String, Id<Function>)> = cx
        .functions
        .iter()
        .filter(|(k, f)| f.ip && !ip_reps.contains(*k))
        .map(|(k, f)| (k.clone(), f.id))
        .collect();
    let doomed: BTreeSet<Id<Function>> = orphans.iter().map(|(_, id)| *id).collect();
    for (key, _) in orphans {
        cx.findings.at(
            ew_interop_api::Code::UNRESOLVED_REFERENCE,
            ew_interop_api::Severity::Error,
            "functions.csv",
            Some(&key),
            None,
            TablesSay::InterruptionPointUndrawn,
        );
        cx.functions.remove(&key);
    }
    if !doomed.is_empty() {
        cx.records
            .retain(|r| !matches!(r, Record::Function(f) if doomed.contains(&f.id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cps(n: u16) -> Vec<CpInfo> {
        (0..n)
            .map(|idx| CpInfo {
                idx,
                designation: parse_ident("key", &format!("P{idx}")).unwrap(),
                side: None,
                clamp: None,
            })
            .collect()
    }

    fn pos_at(g: Grid, kx: i64, ky: i64) -> Pt2 {
        Pt2::new(g.at(kx).unwrap(), g.at(ky).unwrap())
    }

    /// `(idx, i, j, dir)` of every CP of the box, as grid steps relative to `pos`.
    fn steps(g: Grid, pos: Pt2, b: &BoxSpec) -> Vec<(u16, i64, i64, Dir4)> {
        let kx = grid_index(g, pos.x).unwrap();
        let ky = grid_index(g, pos.y).unwrap();
        b.cps
            .iter()
            .map(|c| {
                (
                    c.idx,
                    grid_index(g, Nm(pos.x.0 + c.pos.x.0)).unwrap() - kx,
                    grid_index(g, Nm(pos.y.0 + c.pos.y.0)).unwrap() - ky,
                    c.dir.clone(),
                )
            })
            .collect()
    }

    fn width(g: Grid, pos: Pt2, b: &BoxSpec) -> i64 {
        grid_index(g, Nm(pos.x.0 + b.outline[1].x.0)).unwrap() - grid_index(g, pos.x).unwrap()
    }

    /// Where the CPs of a black box land: two rows (top, bottom) of grid steps, and the width of the box.
    #[test]
    fn cps_split_over_two_rows() {
        use Dir4::{Down, Up};
        // (cp count, grid position, width in steps, `(idx, i, j, dir)` of the CPs asserted)
        type Step = (u16, i64, i64, Dir4);
        type Case = (u16, (i64, i64), i64, &'static [Step]);
        let cases: [Case; 4] = [
            (
                7,
                (11, 23),
                10,
                &[
                    (0, 1, 0, Up),
                    (1, 3, 0, Up),
                    (2, 5, 0, Up),
                    (3, 1, 6, Down),
                    (4, 3, 6, Down),
                    (5, 5, 6, Down),
                    (6, 7, 6, Down),
                ],
            ),
            (
                10,
                (4, 4),
                10,
                &[
                    (0, 1, 0, Up),
                    (1, 3, 0, Up),
                    (2, 5, 0, Up),
                    (3, 7, 0, Up),
                    (4, 9, 0, Up),
                    (5, 1, 6, Down),
                    (6, 3, 6, Down),
                    (7, 5, 6, Down),
                    (8, 7, 6, Down),
                    (9, 9, 6, Down),
                ],
            ),
            (2, (4, 4), 10, &[(0, 1, 0, Up), (1, 1, 6, Down)]),
            (12, (4, 4), 12, &[(5, 11, 0, Up), (11, 11, 6, Down)]),
        ];
        let g = Grid::QET_10PX;
        for (n, (kx, ky), want_width, want) in cases {
            let pos = pos_at(g, kx, ky);
            let b = black_box_geometry(g, pos, &cps(n)).unwrap();
            let got = steps(g, pos, &b);
            assert_eq!(width(g, pos, &b), want_width, "{n} cps: width");
            for w in want {
                assert_eq!(got[w.0 as usize], *w, "{n} cps: cp {}", w.0);
            }
            assert_eq!(b.outline.len(), 4, "{n} cps: outline");
            assert!(b.inner.is_empty(), "{n} cps: inner");
        }
    }

    #[test]
    fn every_point_is_a_grid_point() {
        for (g, kx, ky) in [
            (Grid::QET_10PX, 1001, 1001),
            (Grid::QET_10PX, 37, 37),
            (Grid::QET_10PX, 5, 6),
            (Grid::QET_10PX, 999_983, 7919),
            (Grid::MM4, 1001, 37),
        ] {
            let pos = pos_at(g, kx, ky);
            for n in [1, 2, 7, 10, 12, 13] {
                let b = black_box_geometry(g, pos, &cps(n)).unwrap();
                let points = b
                    .outline
                    .iter()
                    .chain(b.cps.iter().map(|c| &c.pos))
                    .map(|p| Pt2::new(Nm(pos.x.0 + p.x.0), Nm(pos.y.0 + p.y.0)));
                for p in points {
                    assert_eq!(g.at(g.snap(p.x)), Some(p.x), "{kx} {ky} {n}");
                    assert_eq!(g.at(g.snap(p.y)), Some(p.y), "{kx} {ky} {n}");
                }
            }
        }
    }

    #[test]
    fn off_grid_or_overflowing_positions_give_none() {
        let g = Grid::MM4;
        assert!(black_box_geometry(g, Pt2::new(Nm(1), Nm(0)), &cps(2)).is_none());
        let kmax = i64::MAX / 4_000_000;
        let pos = Pt2::new(g.at(kmax - 2).unwrap(), Nm(0));
        assert!(black_box_geometry(g, pos, &cps(2)).is_none());
    }
}
