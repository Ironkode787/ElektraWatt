// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid row sources (doc 11 §8.2): `tube_rows()`, `valve_terminal_rows()` and `medium_rows()`, which the report
//! kinds `tube_list`, `tube_cut_list`, `tube_labels`, `valve_terminal_config` and `medium_overview` and the SQL views
//! `api_v1_fluid_line`, `api_v1_valve_position` and `api_v1_medium` read. Rows are sorted naturally by tag, ties
//! broken by the from end, then by ID.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{MlText, natural_key};
use ew_model::EndpointKey;
use ew_rds::Aspect;
use ew_schema::{
    Channel, Connection, ConnectionKind, Device, DeviceKind, DeviceState, FluidPortRole, Function, Junction,
    LineKind, LineTagScheme, Medium, MediumDef, NumberSpec, Page, Part, StructureNode,
};
use ew_units::Nm;

use crate::fluid_media::{Effective, MediumZones, TubeProps, TubePropsOf, node_net};
use crate::layout::EndPlace;
use crate::nets::{CpRef, NetId};
use crate::query::{Policy, Query};
use crate::{
    ChannelsByCp, FluidTubes, FunctionCps, PageStructure, PlcAddressText, Q, StructureOf, ValveSlot,
    ValveSlots, cp_label, folio_label, is_valve_terminal, short_tag, solenoid_coil, tracked_process_tag,
    tracked_target, valve_functions, valve_solenoids,
};

/// A port role in words ("working" / "werkpoort"), in every language of the derivation's words.
pub fn port_role_text(role: &FluidPortRole) -> MlText {
    crate::text::in_languages(&crate::text::port_role(role))
}

/// A line kind in words, in every language of the derivation's words.
pub fn line_kind_text(kind: &LineKind) -> MlText {
    crate::text::in_languages(&crate::text::line_kind(kind))
}

/// A text in en-GB and nl-NL.
pub fn langs(en: &str, nl: &str) -> MlText {
    MlText::from_langs([
        ("en-GB".parse().expect("tag"), en),
        ("nl-NL".parse().expect("tag"), nl),
    ])
}

/// The location code of a device (`+FIELD`); empty without one.
pub fn location_text(q: &Q, d: Id<Device>) -> String {
    q.get::<StructureOf>(d)
        .render_aspect(Aspect::Location, &ew_rds::RdsSyntax::default())
}

/// One end of a tube row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TubeEnd {
    /// The node.
    pub at: EndpointKey,
    /// Its device, for a device CP.
    pub device: Option<Id<Device>>,
    /// `-201U3-Q1:2`; "tee" for a junction.
    pub text: String,
    /// The port designation; empty for a junction.
    pub port: String,
    /// The port's role.
    pub role: Option<FluidPortRole>,
    /// The device's location code.
    pub location: String,
    /// The end's location node, which an estimate matches (doc 11 §2.4 rule 5): its device's (own, else its page's); a
    /// tee's page's.
    pub location_node: Option<Id<StructureNode>>,
    /// Whether its device stands on the machine, outside every cabinet whatever its location ([`EndPlace::OnMachine`]),
    /// in a project with a cabinet.
    pub on_machine: bool,
    /// The fitting part at this end.
    pub fitting: Option<Id<Part>>,
    /// Whether the port's data names a push-in size: the port takes the tube itself and needs no fitting (doc 11
    /// §2.4 rule 8); false for a tee and where the port's data names none.
    pub push_in: bool,
}

/// A tube's length (doc 11 §2.4 rule 5, §5.4), first match wins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TubeLength {
    /// The length typed for it ([`crate::set_on_tube`]).
    Typed(Nm),
    /// The length of the project's estimate `row` (`fluid.estimates[row]`) for the locations of its two ends; derived,
    /// never stored, printed after "≈".
    Estimate {
        /// The length.
        length: Nm,
        /// The estimate's row in `fluid.estimates`.
        row: usize,
    },
    /// Neither.
    Missing,
}

impl TubeLength {
    /// The length, typed or estimated.
    pub fn value(self) -> Option<Nm> {
        match self {
            TubeLength::Typed(n) | TubeLength::Estimate { length: n, .. } => Some(n),
            TubeLength::Missing => None,
        }
    }

    /// Whether the length is the one the tube is cut to: an estimate is not, and every list prints it, and a sum that
    /// holds it, after "≈".
    pub fn exact(self) -> bool {
        !matches!(self, TubeLength::Estimate { .. })
    }
}

/// One physical tube as the tube list prints it (doc 11 §8.2, FR-FLU-012).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TubeRow {
    /// The tube ID ([`crate::FluidTube::id`]).
    pub id: Id<Connection>,
    /// Its connections.
    pub constituents: Vec<Id<Connection>>,
    /// Its number ("203.1", a frozen tag; [`tube_tag`]); empty without a tag scheme.
    pub tag: String,
    /// The from end: the working port when only the other end is none, else end a.
    pub from: TubeEnd,
    /// The to end.
    pub to: TubeEnd,
    /// The fluid net of the tube.
    pub net: Option<NetId>,
    /// The line kind of the tube's own connection.
    pub line_kind: LineKind,
    /// The effective tube specification.
    pub props: TubeProps,
    /// The length: typed, an estimate or missing.
    pub length: TubeLength,
    /// The cut length: the length and the cut allowance at both ends (doc 11 §2.4 rule 6), not yet rounded; `None`
    /// without a length.
    pub cut_length: Option<Nm>,
    /// The page of the tube's own connection.
    pub page: Option<Id<Page>>,
    /// Whether it is cut and fitted on site, not in the shop (doc 13 §2.1, §9.3).
    pub site: bool,
}

impl TubeEnd {
    /// The end in words, en-GB and nl-NL: its `DT:port`, which prints alike in every language, or "tee" ("T-stuk")
    /// for a junction.
    pub fn words(&self) -> MlText {
        match self.at {
            EndpointKey::Junction(_) => crate::text::in_languages(&crate::text::tube_end_junction()),
            EndpointKey::Cp(..) => langs(&self.text, &self.text),
        }
    }

    /// The end as a text's argument: its `DT:port` as it is, or the words for a junction.
    pub fn arg(&self) -> ew_l10n::TextArg {
        match self.at {
            EndpointKey::Junction(_) => crate::text::tube_end_junction().into(),
            EndpointKey::Cp(..) => self.text.clone().into(),
        }
    }
}

/// Where an end of a tube that changes location stands ([`TubeRow::location_change`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TubePlace {
    /// In a location, printed (`+FLD`; empty for a device without one).
    In(String),
    /// On the machine, under the location of the cabinet the tube comes from or under none.
    OnMachine,
}

impl TubeRow {
    /// Where the tube's from and to ends stand when it crosses a location boundary (doc 11 §3.3, §8.2): between two
    /// locations, or from a laid-out cabinet to a device that stands on the machine under the cabinet's own location or
    /// under none, whose location does not say that it stands elsewhere. Two ends in one location without a cabinet
    /// stand in one place, and so do two in locations that are not apart ([`crate::layout::apart`]: a cabinet and its
    /// door).
    pub fn location_change(&self, q: &Q) -> Option<[TubePlace; 2]> {
        let (a, b) = (&self.from, &self.to);
        if a.device.is_none() || b.device.is_none() {
            return None;
        }
        if let (Some(x), Some(y), false, false) =
            (a.location_node, b.location_node, a.on_machine, b.on_machine)
            && !crate::layout::apart(q, x, y)
        {
            return None;
        }
        let place = |end: &TubeEnd, other: &TubeEnd| {
            let unnamed = end.location.is_empty() || end.location == other.location;
            let from_cabinet = !other.on_machine
                && (other.location_node).is_some_and(|n| crate::layout::cabinet_of(q, n).is_some());
            if end.on_machine && from_cabinet && unnamed {
                TubePlace::OnMachine
            } else {
                TubePlace::In(end.location.clone())
            }
        };
        let places = [place(a, b), place(b, a)];
        (places[0] != places[1]).then_some(places)
    }

    /// The tube as the lists and messages name it, en-GB and nl-NL: its line tag, else its two ends
    /// (`-201U3-Q1:2 → -203Q1:A`, "tee → -203Q1:A").
    pub fn name(&self) -> MlText {
        if !self.tag.is_empty() {
            return langs(&self.tag, &self.tag);
        }
        crate::text::in_languages(&crate::text::tube_ends(self.from.arg(), self.to.arg()))
    }

    /// The tube's name ([`TubeRow::name`]) as a text's argument, so that a text that names it prints it in its own
    /// language.
    pub fn name_arg(&self) -> ew_l10n::TextArg {
        if self.tag.is_empty() {
            crate::text::tube_ends(self.from.arg(), self.to.arg()).into()
        } else {
            self.tag.clone().into()
        }
    }
}

/// Counter `counter` of page `page` as a tube prints it under the scheme `page_counter`: `{page}.{counter}`.
pub fn counter_tag(page: Option<&Page>, counter: u32) -> String {
    format!("{}.{counter}", page.map(folio_label).unwrap_or_default())
}

/// The line whose stored number is the number of the tube fluid line `line` is part of: the first that holds a number of
/// one's own, the tube's own line ([`crate::FluidTube::id`]) before its others, else the own line.
pub fn tube_number_line(q: &Q, line: Id<Connection>) -> Option<&Connection> {
    let connections = q.connections();
    let (own, lines) = crate::tube_of(q, line).map_or((line, Vec::new()), |t| (t.id, t.constituents));
    std::iter::once(own)
        .chain(lines)
        .filter_map(|l| connections.get(l))
        .find(|c| matches!(c.number, NumberSpec::Frozen(_)))
        .or_else(|| connections.get(own))
        .map(|c| &**c)
}

/// The number of the tube fluid line `line` is part of (doc 11 §2.4 rule 4), empty where it has none, as a line that is
/// no tube ([`crate::fluid::port_mounted`]) has none, whatever counter it keeps: one number, which every page the tube runs over prints and Properties, the lists, the checks and every message show
/// ([`tube_number_line`]).
pub fn tube_tag(q: &Q, line: Id<Connection>) -> String {
    tube_number_line(q, line)
        .filter(|c| crate::fluid::port_mounted(q, c).is_none())
        .map(|c| line_tag(q, c))
        .unwrap_or_default()
}

/// The line tag that fluid line `c` stores (FR-FLU-011): a frozen tag; under the scheme `page_counter` an assigned
/// counter ([`counter_tag`]); else empty.
fn line_tag(q: &Q, c: &Connection) -> String {
    match &c.number {
        NumberSpec::Frozen(t) => t.as_str().to_owned(),
        NumberSpec::Assigned(a)
            if q.project().settings.fluid.line_tags == Some(LineTagScheme::PageCounter) =>
        {
            let pages = q.table::<Page>();
            counter_tag(c.page.and_then(|p| pages.get(p)).map(|p| &**p), a.counter)
        }
        _ => String::new(),
    }
}

/// The end `at` of a tube, with the fitting part at it.
pub(crate) fn tube_end(q: &Q, at: EndpointKey, fitting: Option<Id<Part>>) -> TubeEnd {
    match at {
        EndpointKey::Cp(f, idx) => {
            let device = q.functions().get(f).and_then(|x| x.device);
            let cps = q.get::<FunctionCps>(f);
            let cp = cps.iter().find(|c| c.idx == idx);
            TubeEnd {
                at,
                device,
                text: cp_label(q, CpRef::new(f, idx)),
                port: cp.map(|c| c.designation.clone()).unwrap_or_default(),
                role: cp.and_then(|c| c.port_role.clone()),
                location: device.map(|d| location_text(q, d)).unwrap_or_default(),
                location_node: device.and_then(|d| q.get::<StructureOf>(d).node(Aspect::Location)),
                on_machine: (crate::layout::laid_locations(q).into_iter().next()).is_some_and(|loc| {
                    matches!(
                        crate::layout::device_place(q, device, Some(loc)),
                        EndPlace::OnMachine(_)
                    )
                }),
                fitting,
                push_in: cp.is_some_and(|c| {
                    crate::port_data(q, f, &c.designation).is_some_and(|d| d.push_in_od.is_some())
                }),
            }
        }
        EndpointKey::Junction(j) => TubeEnd {
            at,
            device: None,
            text: "tee".to_owned(),
            port: String::new(),
            role: None,
            location: String::new(),
            location_node: q
                .table::<Junction>()
                .get(j)
                .and_then(|j| q.get::<PageStructure>(j.page).node(Aspect::Location)),
            on_machine: false,
            fitting,
            push_in: false,
        },
    }
}

/// The steps from location `node` up to location `to` (0 where they are one), `None` where `to` does not contain it.
pub(crate) fn steps_up(q: &Q, node: Id<StructureNode>, to: Id<StructureNode>) -> Option<u32> {
    let nodes = q.structure_nodes();
    let (mut at, mut steps) = (Some(node), 0u32);
    while let Some(n) = at {
        if n == to {
            return Some(steps);
        }
        // A parent chain longer than the table is a cycle no valid snapshot holds: no match.
        if steps as usize > nodes.len() {
            return None;
        }
        at = nodes.get(n).and_then(|r| r.parent);
        steps += 1;
    }
    None
}

/// The estimate of a tube whose ends stand in `ends` (doc 11 §2.4 rule 5, §5.4): the row of the project's
/// `fluid.estimates` whose two locations still exist and each contain one end, in either order, the row of the fewest
/// steps up from the ends winning, ties to the earlier row; with its index.
fn estimate_of(q: &Q, ends: [Option<Id<StructureNode>>; 2]) -> Option<(usize, Nm)> {
    let [Some(e1), Some(e2)] = ends else {
        return None;
    };
    let nodes = q.structure_nodes();
    let mut best: Option<(u32, usize, Nm)> = None;
    for (i, row) in q.project().settings.fluid.estimates.iter().enumerate() {
        if nodes.get(row.a).is_none() || nodes.get(row.b).is_none() {
            continue;
        }
        let pair = |x, y| Some(steps_up(q, e1, x)? + steps_up(q, e2, y)?);
        let Some(steps) = [pair(row.a, row.b), pair(row.b, row.a)]
            .into_iter()
            .flatten()
            .min()
        else {
            continue;
        };
        if best.is_none_or(|(s, ..)| steps < s) {
            best = Some((steps, i, row.length));
        }
    }
    best.map(|(_, i, n)| (i, n))
}

/// Whether a role makes an end the "from" end of a tube: a valve's working port.
fn feeds(role: &Option<FluidPortRole>) -> bool {
    matches!(role, Some(FluidPortRole::Working2 | FluidPortRole::Working4))
}

/// The cut allowance at each end of a tube (`fluid.cut_allowance`); none set, or a negative one, which Fluid settings…
/// refuses, counts as none.
pub fn cut_allowance(q: &Q) -> Nm {
    q.project()
        .settings
        .fluid
        .cut_allowance
        .filter(|n| n.0 > 0)
        .unwrap_or(Nm(0))
}

/// `tube_rows()` (doc 11 §8.2): one row per physical tube ([`crate::FluidTubes`]). Policy Memo.
#[derive(Debug)]
pub struct TubeRows;

impl Query for TubeRows {
    type Key = ();
    type Value = Vec<TubeRow>;
    const FAMILY: &'static str = "tube_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<TubeRow>> {
        let connections = q.connections();
        let spaces = crate::layout::laid_locations(q);
        let allowance = cut_allowance(q);
        let mut out = Vec::new();
        for tube in q.get::<FluidTubes>(()).iter() {
            let Some(own) = connections.get(tube.id) else {
                continue;
            };
            let ConnectionKind::Fluid(line) = &own.kind else {
                continue;
            };
            // The fitting of a tube end: the constituent's fitting at the end it has there.
            let fitting_at = |at: EndpointKey| {
                tube.constituents.iter().find_map(|c| {
                    let c = connections.get(*c)?;
                    let ConnectionKind::Fluid(l) = &c.kind else {
                        return None;
                    };
                    if EndpointKey::of(&c.a) == Some(at) {
                        l.fitting_a.as_ref().map(|p| p.copy)
                    } else if EndpointKey::of(&c.b) == Some(at) {
                        l.fitting_b.as_ref().map(|p| p.copy)
                    } else {
                        None
                    }
                })
            };
            let mut from = tube_end(q, tube.ends[0], fitting_at(tube.ends[0]));
            let mut to = tube_end(q, tube.ends[1], fitting_at(tube.ends[1]));
            if feeds(&to.role) && !feeds(&from.role) {
                std::mem::swap(&mut from, &mut to);
            }
            let length = match crate::set_on_tube(q, tube.id).length {
                Some(n) => TubeLength::Typed(n),
                None => estimate_of(q, [from.location_node, to.location_node]).map_or(
                    TubeLength::Missing,
                    |(row, length)| TubeLength::Estimate { length, row },
                ),
            };
            let cut_length = length
                .value()
                .and_then(|n| n.0.checked_add(allowance.0.saturating_mul(2)).map(Nm));
            let site = crate::layout::site_ends(q, [false, false], [from.device, to.device], &spaces).made;
            out.push(TubeRow {
                id: tube.id,
                constituents: tube.constituents.clone(),
                tag: tube_tag(q, tube.id),
                net: node_net(q, tube.ends[0]),
                from,
                to,
                line_kind: line.line_kind.clone(),
                props: (*q.get::<TubePropsOf>(tube.id)).clone(),
                length,
                cut_length,
                page: own.page,
                site,
            });
        }
        out.sort_by(|a, b| {
            natural_key(&a.tag)
                .cmp(&natural_key(&b.tag))
                .then_with(|| natural_key(&a.from.text).cmp(&natural_key(&b.from.text)))
                .then_with(|| natural_key(&a.to.text).cmp(&natural_key(&b.to.text)))
                .then_with(|| a.id.cmp(&b.id))
        });
        Arc::new(out)
    }
}

/// What a row of the valve-terminal configuration is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VtSlot {
    /// The terminal or one of its modules.
    Module,
    /// A valve position holding a valve.
    Valve,
    /// A position holding a blanking plate.
    Blank,
    /// An empty position.
    Empty,
}

/// One row of the valve-terminal configuration (doc 11 §8.2, FR-FLU-015).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VtRow {
    /// The valve terminal.
    pub terminal: Id<Device>,
    /// The module (the terminal itself for its own row).
    pub module: Id<Device>,
    /// The module's position in the terminal (none for the terminal's own row).
    pub module_position: Option<u32>,
    /// The valve position (none for a module row).
    pub position: Option<u32>,
    /// What the row is.
    pub slot: VtSlot,
    /// The valve or blanking plate.
    pub device: Option<Id<Device>>,
    /// The solenoids the valve part declares.
    pub solenoids: Vec<String>,
    /// The channels bound to the valve's coils, in solenoid order.
    pub channels: Vec<Id<Channel>>,
    /// The printed addresses ("Q0.1").
    pub addresses: Option<String>,
    /// The valve's manual function text.
    pub function_text: MlText,
    /// The tracked process tag.
    pub process_tag: Option<String>,
    /// The tracked target.
    pub target: Option<Id<Device>>,
    /// The valve's or plate's state.
    pub state: Option<DeviceState>,
}

/// The part number a device's own part prints ([`crate::printed_number`]); empty without.
pub fn part_number(q: &Q, d: Id<Device>) -> String {
    q.devices()
        .get(d)
        .and_then(|dev| dev.own_part().map(|u| crate::printed_number(q, &u.part)))
        .unwrap_or_default()
}

/// The channels bound to a valve's coils, in solenoid order of its part.
pub fn valve_channels(q: &Q, valve: Id<Device>) -> (Vec<String>, Vec<Id<Channel>>) {
    let parts = q.parts();
    let solenoids: Vec<ew_mltext::Ident> = q
        .devices()
        .get(valve)
        .and_then(|d| {
            d.parts.iter().find_map(|u| {
                parts
                    .get(u.part.copy)
                    .and_then(|c| valve_solenoids(&c.item).map(<[_]>::to_vec))
            })
        })
        .unwrap_or_default();
    let bound = q.get::<ChannelsByCp>(());
    let mut channels = Vec::new();
    for s in &solenoids {
        if let Some(cp) = solenoid_coil(q, valve, s) {
            channels.extend(bound.at_cp(cp.function, cp.idx));
        }
    }
    (
        solenoids.iter().map(|s| s.as_str().to_owned()).collect(),
        channels,
    )
}

/// `valve_terminal_rows()` (doc 11 §8.2): per valve terminal (in natural tag order) a row for the terminal, then per
/// child in position order a row for the child and, for a module with valve positions, a row per position. A
/// terminal that is its own valve module (positions of its own, no child with positions) has a row per position after
/// its own, and the valves in them have no module row. Policy Memo.
#[derive(Debug)]
pub struct ValveTerminalRows;

impl Query for ValveTerminalRows {
    type Key = ();
    type Value = Vec<VtRow>;
    const FAMILY: &'static str = "valve_terminal_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<VtRow>> {
        let devices = q.devices();
        let mut terminals: Vec<(String, Id<Device>)> = devices
            .ids()
            .filter(|d| is_valve_terminal(q, *d))
            .map(|d| (short_tag(q, d), d))
            .collect();
        terminals.sort_by(|a, b| natural_key(&a.0).cmp(&natural_key(&b.0)).then(a.1.cmp(&b.1)));
        let module_row = |terminal, module, module_position| VtRow {
            terminal,
            module,
            module_position,
            position: None,
            slot: VtSlot::Module,
            device: None,
            solenoids: Vec::new(),
            channels: Vec::new(),
            addresses: None,
            function_text: MlText::default(),
            process_tag: None,
            target: None,
            state: None,
        };
        // A module's row, then a row per valve position of it; its slots.
        let module_rows = |out: &mut Vec<VtRow>, vt: Id<Device>, module: Id<Device>, module_position| {
            out.push(module_row(vt, module, module_position));
            let slots = q.get::<ValveSlots>(module);
            for (i, slot) in slots.slots.iter().enumerate() {
                let p = u32::try_from(i + 1).unwrap_or(u32::MAX);
                let mut row = module_row(vt, module, module_position);
                row.position = Some(p);
                match slot {
                    ValveSlot::Valve { device, state } => {
                        let (solenoids, channels) = valve_channels(q, *device);
                        let addresses = valve_functions(q, *device)
                            .first()
                            .and_then(|f| q.get::<PlcAddressText>(*f).text.clone());
                        row.slot = VtSlot::Valve;
                        row.device = Some(*device);
                        row.solenoids = solenoids;
                        row.channels = channels;
                        row.addresses = addresses;
                        row.process_tag = tracked_process_tag(q, *device);
                        row.target = tracked_target(q, *device);
                        // Its own text, else what it drives': a used valve carries none (doc 10 §3.4).
                        row.function_text = std::iter::once(*device)
                            .chain(row.target)
                            .map(|d| crate::auto_function_text(q, d))
                            .find(|t| !t.is_empty())
                            .unwrap_or_default();
                        row.state = Some(state.clone());
                    }
                    ValveSlot::Blank { device } => {
                        row.slot = VtSlot::Blank;
                        row.device = Some(*device);
                        row.state = devices.get(*device).map(|d| d.state.clone());
                    }
                    ValveSlot::Empty => row.slot = VtSlot::Empty,
                }
                out.push(row);
            }
            slots
        };
        let mut out = Vec::new();
        for (_, vt) in terminals {
            // A terminal that is its own valve module (the starter EW-GEN-VTM-1: valve positions of its own and no
            // child that has them) lists its own positions; the valves in them are no modules of it (doc 11 §2.6).
            let own_module = !q
                .idx()
                .device_children(vt)
                .any(|c| crate::fluid::valve_positions(q, c).is_some());
            let seated: Vec<Id<Device>> = if own_module {
                module_rows(&mut out, vt, vt, None)
                    .slots
                    .iter()
                    .filter_map(|s| match s {
                        ValveSlot::Valve { device, .. } | ValveSlot::Blank { device } => Some(*device),
                        ValveSlot::Empty => None,
                    })
                    .collect()
            } else {
                out.push(module_row(vt, vt, None));
                Vec::new()
            };
            let mut children: Vec<(u32, Id<Device>)> = q
                .idx()
                .device_children(vt)
                .filter(|c| !seated.contains(c))
                .map(|c| (devices.get(c).and_then(|d| d.position).unwrap_or(u32::MAX), c))
                .collect();
            children.sort();
            for (position, module) in children {
                // A PLC module's place is its slot beside the head, as its station view numbers it; a sub-base's its
                // position on the terminal.
                let module_position = match devices.get(module).filter(|d| crate::in_module_row(d)) {
                    Some(_) => crate::module_slot(q, module).and_then(|s| match s {
                        crate::Slot::Positional(n) => Some(n),
                        crate::Slot::Rack { slot, .. } => Some(u32::from(slot)),
                        crate::Slot::Unresolved => None,
                    }),
                    None => (position != u32::MAX).then_some(position),
                };
                module_rows(&mut out, vt, module, module_position);
            }
        }
        Arc::new(out)
    }
}

/// One project medium as the medium overview prints it (doc 11 §8.2, FR-FLU-016).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MediumRow {
    /// The medium.
    pub medium: Id<Medium>,
    /// Its definition points, as `DT:port`, in natural order.
    pub sources: Vec<String>,
    /// The valves whose port 1 and the actuators whose consumer port lie in a net carrying it (not as exhaust), in
    /// natural tag order.
    pub consumers: Vec<Id<Device>>,
}

/// `medium_rows()` (doc 11 §8.2): one row per project medium, in natural order of its name. Policy Memo.
#[derive(Debug)]
pub struct MediumRows;

impl Query for MediumRows {
    type Key = ();
    type Value = Vec<MediumRow>;
    const FAMILY: &'static str = "medium_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<MediumRow>> {
        let zones = q.get::<MediumZones>(());
        // The nets carrying each medium, not as exhaust.
        let carries =
            |net: NetId, m: Id<Medium>| zones.keys(net).any(|(k, _)| k.root() == m && !k.is_exhaust());
        // The ports a device takes the medium in by, the consumers of doc 11 §8.2: a valve function's supply port
        // (role supply1) and an actuator's consumer port (a cylinder's A or B), so a medium set on a working line
        // counts the actuator it feeds.
        let mut supply: Vec<(Id<Device>, NetId)> = Vec::new();
        for d in q.devices().ids() {
            let valves = valve_functions(q, d);
            // Of an actuator, the ports its force and its air are read from (its consumer ports).
            if crate::is_actuator(q, d) {
                let ports = crate::actuator_working_ports(q, d);
                let nets = ports
                    .into_iter()
                    .filter_map(|(f, idx)| node_net(q, EndpointKey::Cp(f, idx)));
                supply.extend(nets.map(|n| (d, n)));
            }
            for f in q.idx().functions_of_device(d) {
                for cp in q.get::<FunctionCps>(f).iter() {
                    let takes = match cp.port_role {
                        Some(FluidPortRole::Supply1) => valves.contains(&f),
                        Some(FluidPortRole::Consumer) => true,
                        _ => false,
                    };
                    if takes && let Some(net) = node_net(q, EndpointKey::Cp(f, cp.idx)) {
                        supply.push((d, net));
                    }
                }
            }
        }
        let mut rows: Vec<(String, MediumRow)> = Vec::new();
        for (id, m) in q.table::<Medium>().iter() {
            let mut sources: Vec<String> = q
                .table::<MediumDef>()
                .iter()
                .filter(|(_, d)| d.medium == id)
                .filter_map(|(_, d)| match EndpointKey::of(&d.at)? {
                    EndpointKey::Cp(f, idx) => Some(cp_label(q, CpRef::new(f, idx))),
                    EndpointKey::Junction(_) => None,
                })
                .collect();
            sources.sort_by_key(|s| natural_key(s));
            let consumers: BTreeSet<Id<Device>> = supply
                .iter()
                .filter(|(_, n)| carries(*n, id))
                .map(|(d, _)| *d)
                .collect();
            let mut consumers: Vec<Id<Device>> = consumers.into_iter().collect();
            consumers.sort_by_key(|d| natural_key(&short_tag(q, *d)));
            rows.push((
                m.name.neutral_or_first().unwrap_or_default().to_owned(),
                MediumRow {
                    medium: id,
                    sources,
                    consumers,
                },
            ));
        }
        rows.sort_by(|a, b| {
            natural_key(&a.0)
                .cmp(&natural_key(&b.0))
                .then(a.1.medium.cmp(&b.1.medium))
        });
        Arc::new(rows.into_iter().map(|(_, r)| r).collect())
    }
}

/// The effective medium of a net as text: the key's text, "mixed", or empty.
pub fn medium_text(q: &Q, net: Option<NetId>) -> MlText {
    match net.map(|n| q.get::<MediumZones>(()).effective(n)) {
        Some(Effective::One(k)) => k.text(q),
        Some(Effective::Mixed) => crate::text::in_languages(&text!("medium-mixed")),
        _ => MlText::default(),
    }
}

/// What a medium is, in words ("Pneumatic", "Vacuum", "Hydraulic"); empty for a discipline no tube has.
pub fn medium_kind_text(d: &ew_schema::Discipline) -> MlText {
    use ew_schema::Discipline as D;
    let words = match d {
        D::Pneumatic => text!("medium-kind-pneumatic"),
        D::Vacuum => text!("medium-kind-vacuum"),
        D::Hydraulic => text!("medium-kind-hydraulic"),
        _ => return MlText::default(),
    };
    crate::text::in_languages(&words)
}

/// Whether a device is a blanking plate.
pub fn is_blanking_plate(q: &Q, d: Id<Device>) -> bool {
    q.devices()
        .get(d)
        .is_some_and(|x| x.kind == Some(DeviceKind::BlankingPlate))
}

/// A valve's valve function, the first in ID order.
pub fn valve_function(q: &Q, valve: Id<Device>) -> Option<Id<Function>> {
    valve_functions(q, valve).first().copied()
}

/// A tube specification as one text, "PU 6×4 BU": the material, the diameters and the colour it sets, else its part's
/// number; empty when it sets none.
pub fn tube_spec_text(q: &Q, t: &ew_schema::TubeSpec) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(m) = &t.material {
        parts.push(m.code().to_owned());
    }
    if let (Some(od), Some(id)) = (t.od, t.id) {
        parts.push(format!("{}×{}", crate::mm_micro(od), crate::mm_micro(id)));
    }
    if let Some(c) = t.colour.as_ref().map(crate::colour_text) {
        parts.push(c);
    }
    if parts.is_empty()
        && let Some(c) = t.part.as_ref().and_then(|p| crate::printed_part(q, p))
    {
        parts.push(c.item.part_number.as_str().to_owned());
    }
    parts.join(" ")
}
