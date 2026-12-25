// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Actuators and their cylinder sensors (doc 11 §3.4, doc 11 §8.2, doc 10 §3.3): the mounts, the mark's place, the
//! sensor's input and its way, its function text, the free inputs and `actuator_rows()`.
//!
//! - An **actuator** is a device with a function on a FnDef whose first category is `CylinderFluid`, or a device a
//!   sensor is mounted on ([`is_actuator`]).
//! - A **mark FnDef** has no connection points and a category level `CylinderSensor` ([`FnDef::is_mark`]), and takes
//!   none of its part's pins; a **sensor** is a device whose main function is on one ([`mark_function`]); a part is
//!   **mountable** when its template's main entry is on one ([`mountable`]). The sensor's **electrical function** is
//!   its first other function with physical electrical CPs ([`electrical_function`]).
//! - The **mount** is a `DeviceLink {from: sensor, to: actuator, kind: senses, at}` ([`SensorMounts`]).
//! - The **input** is the channel whose manual or traced target is a function of the sensor: plugged when manual, wired
//!   when traced ([`sensor_input`]).
//! - The **mark's place** beside the actuator's main representation is [`sensor_mark_place`] (rule 3).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::MlText;
use ew_rds::Aspect;
use ew_schema::{
    Channel, ChannelKind, ChannelState, Device, DeviceLink, DeviceLinkKind, Dir4, Discipline, Endpoint,
    FluidPortRole, FnDef, Function, LibRef, Page, Part, PortMode, RepType, Representation, SensorPosition,
    SlotKind, StructureNode, SymbolDef,
};
use ew_units::{Grid, Nm, Orient2, Pt2};

use crate::query::{Policy, Query};
use crate::{
    ChannelAddr, ChannelAddresses, ChannelTargets, ChannelsByTarget, DrawnPageOrder, FunctionCps,
    MainFunction, MainRep, ModuleOrder, PageRef, PageStructure, Q, RepAnchorCell, StructureOf, oriented_dir,
    page_grid, rep_cp_end, rep_point, short_tag, slot_shown, station_of, stations,
};

/// Whether a function on `def` makes its device an actuator: the FnDef's first category is `CylinderFluid`.
pub fn is_actuator_def(def: &FnDef) -> bool {
    def.category.0.as_str() == "CylinderFluid"
}

/// Whether `part` is mountable (doc 11 §3.4 rule 2): its template's main entry is on a mark FnDef, as `is_mark_def`
/// tells of the entry's FnDef (the caller reads it where it holds the definitions: a project, a transaction, a
/// library).
pub fn mountable(part: &Part, is_mark_def: impl Fn(&LibRef) -> bool) -> bool {
    part.function_template
        .iter()
        .find(|e| e.main)
        .is_some_and(|e| is_mark_def(&e.fndef))
}

/// Whether a part is mountable by the project's FnDef copies ([`mountable`]).
pub fn part_mountable(q: &Q, part: &Part) -> bool {
    mountable(part, |r| {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        q.fndefs().get(def).is_some_and(|d| d.item.is_mark())
    })
}

/// The FnDef of a function in the project's copies.
fn def_of(q: &Q, f: Id<Function>) -> Option<&Arc<ew_schema::LibCopy<FnDef>>> {
    q.fndefs().get(q.functions().get(f)?.def)
}

/// The mark function of a sensor: its main function when that is on a mark FnDef; `None` for any other device.
pub fn mark_function(q: &Q, sensor: Id<Device>) -> Option<Id<Function>> {
    let main = (*q.get::<MainFunction>(sensor))?;
    def_of(q, main).is_some_and(|d| d.item.is_mark()).then_some(main)
}

/// The electrical function of a sensor (doc 11 §3.4 rule 2): its first other function, in ID order, with a physical
/// electrical CP; `None` for a sensor that is plugged only.
pub fn electrical_function(q: &Q, sensor: Id<Device>) -> Option<Id<Function>> {
    let main = *q.get::<MainFunction>(sensor);
    let mut others: Vec<Id<Function>> = q
        .idx()
        .functions_of_device(sensor)
        .filter(|f| Some(*f) != main)
        .collect();
    others.sort();
    others.into_iter().find(|f| {
        q.get::<FunctionCps>(*f)
            .iter()
            .any(|cp| cp.physical && cp.discipline == Discipline::Electrical)
    })
}

/// One mount: a sensor at its position on an actuator.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mount {
    /// The link.
    pub link: Id<DeviceLink>,
    /// The sensor.
    pub sensor: Id<Device>,
    /// The actuator.
    pub actuator: Id<Device>,
    /// The position; `None` for a link a newer or an older program wrote without one.
    pub at: Option<SensorPosition>,
}

/// The value of [`SensorMounts`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Mounts {
    /// By sensor, its first mount (link ID order).
    pub by_sensor: BTreeMap<Id<Device>, Mount>,
    /// By actuator, its mounts in position order ([`position_rank`], then link ID).
    pub by_actuator: BTreeMap<Id<Device>, Vec<Mount>>,
    /// The mounts that close a round ([`round_free`]), in link ID order: they count for nothing, and EW-FL-024 names
    /// them.
    pub rounds: Vec<Mount>,
}

/// The devices `device` hangs under by its own record, as EW-INV-015 judges it: the strip of a terminal, the parent.
pub fn held_by(device: &Device) -> [Option<Id<Device>>; 2] {
    [device.aspects.terminal.as_ref().map(|t| t.strip), device.parent]
}

/// The `senses` links `links`, given in link ID order, without those that close a round, and those that do: a link whose
/// actuator takes its structure from its sensor, over the links before it, a strip or a parent (`above`), or is the
/// sensor itself. An edit cannot make one (EW-INV-015), a file can hold one (ADR-0009 amendment 11). It is cut here,
/// before any query follows a mount: a round that a query met would leave every value above it unkept, so that each
/// reader computed them again and a check of the project did not end.
pub fn round_free<L: AsRef<DeviceLink>>(
    links: impl IntoIterator<Item = L>,
    above: impl Fn(Id<Device>) -> [Option<Id<Device>>; 2],
) -> (Vec<L>, Vec<L>) {
    let mut actuator_of: BTreeMap<Id<Device>, Id<Device>> = BTreeMap::new();
    let (mut kept, mut rounds) = (Vec::new(), Vec::new());
    for l in links {
        let (from, to) = (l.as_ref().from, l.as_ref().to);
        let mut seen = BTreeSet::new();
        let mut open = vec![to];
        while let Some(d) = open.pop() {
            if seen.insert(d) {
                open.extend(actuator_of.get(&d));
                open.extend(above(d).into_iter().flatten());
            }
        }
        if seen.contains(&from) {
            rounds.push(l);
        } else {
            actuator_of.entry(from).or_insert(to);
            kept.push(l);
        }
    }
    (kept, rounds)
}

/// `sensor_mounts()`: every `senses` link between two devices of the project, by sensor and by actuator, those that
/// close a round apart. Memo: a cut-off point over the device-link table.
#[derive(Debug)]
pub struct SensorMounts;

impl Query for SensorMounts {
    type Key = ();
    type Value = Mounts;
    const FAMILY: &'static str = "sensor_mounts";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Mounts> {
        let devices = q.devices();
        let links = (q.table::<DeviceLink>().iter()).map(|(_, l)| l).filter(|l| {
            l.kind == DeviceLinkKind::Senses && devices.contains(l.from) && devices.contains(l.to)
        });
        let (kept, rounds) = round_free(links, |d| devices.get(d).map_or([None; 2], |d| held_by(d)));
        let mount = |l: &DeviceLink| Mount {
            link: l.id,
            sensor: l.from,
            actuator: l.to,
            at: l.at.clone(),
        };
        let mut out = Mounts {
            rounds: rounds.into_iter().map(|l| mount(l)).collect(),
            ..Mounts::default()
        };
        for l in kept {
            let m = mount(l);
            out.by_sensor.entry(l.from).or_insert_with(|| m.clone());
            out.by_actuator.entry(l.to).or_default().push(m);
        }
        for list in out.by_actuator.values_mut() {
            list.sort_by(|a, b| {
                (position_rank(a.at.as_ref()), a.link).cmp(&(position_rank(b.at.as_ref()), b.link))
            });
        }
        Arc::new(out)
    }
}

/// The order of positions (doc 11 §3.4 rule 11): retracted, the intermediates by their number, extended, then a
/// position of a newer format and none.
pub fn position_rank(at: Option<&SensorPosition>) -> (u8, u16) {
    match at {
        Some(SensorPosition::Retracted) => (0, 0),
        Some(SensorPosition::Intermediate(n)) => (1, *n),
        Some(SensorPosition::Extended) => (2, 0),
        Some(SensorPosition::Unknown(_)) => (3, 0),
        None => (4, 0),
    }
}

/// The mount of a sensor; `None` for a device mounted nowhere, or by a link that closes a round.
pub fn mount_of(q: &Q, sensor: Id<Device>) -> Option<Mount> {
    q.get::<SensorMounts>(()).by_sensor.get(&sensor).cloned()
}

/// The mounts on an actuator, in position order.
pub fn sensors_of(q: &Q, actuator: Id<Device>) -> Vec<Mount> {
    q.get::<SensorMounts>(())
        .by_actuator
        .get(&actuator)
        .cloned()
        .unwrap_or_default()
}

/// Whether a device is an actuator (doc 11 §3.4): a function of it on a FnDef whose first category is
/// `CylinderFluid`, or a sensor mounted on it.
pub fn is_actuator(q: &Q, device: Id<Device>) -> bool {
    q.idx()
        .functions_of_device(device)
        .any(|f| def_of(q, f).is_some_and(|d| is_actuator_def(&d.item)))
        || q.get::<SensorMounts>(()).by_actuator.contains_key(&device)
}

/// `field_location(page, valve)` (doc 11 §3.4 rule 14): the location a new actuator on `page` takes, driven by `valve`
/// where one drives it; first match wins:
///
/// 1. the location most of the actuators drawn on the page stand in;
/// 2. the location most of the project's actuators stand in;
/// 3. where the valve's location (without a valve, the page's) has a layout space: of the locations without one, the
///    one most of the project's devices stand in;
/// 4. the valve's location (without a valve, the page's); `None` without one.
///
/// Of two with as many the first in the project's structure order. A location no device stands in (one that only an
/// external reference names) is never taken before the last step.
pub fn field_location(q: &Q, page: Id<Page>, valve: Option<Id<Device>>) -> Option<Id<StructureNode>> {
    let stands = |d: Id<Device>| q.get::<StructureOf>(d).node(Aspect::Location);
    let order: BTreeMap<Id<StructureNode>, usize> = (crate::structure_order(q).into_iter().enumerate())
        .map(|(i, (node, _))| (node, i))
        .collect();
    let most = |nodes: &mut dyn Iterator<Item = Id<StructureNode>>| {
        let mut count: BTreeMap<Id<StructureNode>, usize> = BTreeMap::new();
        for n in nodes {
            *count.entry(n).or_default() += 1;
        }
        count
            .into_iter()
            .min_by_key(|(n, c)| (std::cmp::Reverse(*c), order.get(n).copied()))
            .map(|(n, _)| n)
    };
    let actuators: Vec<Id<Device>> = q.devices().ids().filter(|d| is_actuator(q, *d)).collect();
    let drawn = |d: Id<Device>| {
        q.idx()
            .functions_of_device(d)
            .any(|f| (q.idx().reps_of_function(f)).any(|r| q.reps().get(r).is_some_and(|r| r.page == page)))
    };
    if let Some(n) = most(&mut actuators.iter().copied().filter(|d| drawn(*d)).filter_map(stands))
        .or_else(|| most(&mut actuators.iter().copied().filter_map(stands)))
    {
        return Some(n);
    }
    let from = match valve {
        Some(v) => stands(v),
        None => q.get::<PageStructure>(page).node(Aspect::Location),
    };
    let laid = |n: &Id<StructureNode>| crate::layout::cabinet_of(q, *n).is_some();
    let field = from
        .filter(laid)
        .and_then(|_| most(&mut (q.devices().ids()).filter_map(stands).filter(|n| !laid(n))));
    field.or(from)
}

/// The way a sensor reaches its input (doc 11 §3.4 rule 8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SensorWay {
    /// The channel's manual target is a function of the sensor.
    Plugged,
    /// The channel's traced target is a function of the sensor.
    Wired,
}

/// A sensor's input.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SensorInput {
    /// The channel.
    pub channel: Id<Channel>,
    /// Its module.
    pub module: Id<Device>,
    /// The way.
    pub way: SensorWay,
}

/// `sensor_input(sensor)` (doc 11 §3.4 rule 8): the channel, lowest ID first, whose manual or traced target is a
/// function of the sensor, plugged when manual and wired when traced; `None` when no channel targets it.
pub fn sensor_input(q: &Q, sensor: Id<Device>) -> Option<SensorInput> {
    let targeted = q.get::<ChannelsByTarget>(());
    let channels = q.table::<Channel>();
    let mut found: Vec<(Id<Channel>, Id<Function>)> = q
        .idx()
        .functions_of_device(sensor)
        .flat_map(|f| {
            targeted
                .targets
                .get(&f)
                .into_iter()
                .flatten()
                .map(move |c| (*c, f))
        })
        .collect();
    found.sort();
    let (channel, f) = *found.first()?;
    let c = channels.get(channel)?;
    Some(SensorInput {
        channel,
        module: c.module,
        way: if c.target == Some(f) {
            SensorWay::Plugged
        } else {
            SensorWay::Wired
        },
    })
}

/// The address text of a channel as drawings print it ("I0.3"); `None` when it does not resolve.
pub fn channel_address_text(q: &Q, channel: Id<Channel>) -> Option<String> {
    let module = q.table::<Channel>().get(channel)?.module;
    q.get::<ChannelAddresses>(module)
        .iter()
        .find(|e| e.channel == channel)
        .and_then(|e| match &e.address {
            ChannelAddr::At { text, .. } => Some(text.clone()),
            _ => None,
        })
}

/// The place of a representation as a cross-reference names it: `<folio>-<cell>`, the folio alone off the frame
/// grid ("105-C4", "105"); `None` for a representation that is not there. It reads [`DrawnPageOrder`]: the actuator
/// list's rows print it and feed the report pagination.
pub fn rep_place_text(q: &Q, rep: Id<Representation>) -> Option<String> {
    let page = q.reps().get(rep)?.page;
    let folio = q
        .get::<DrawnPageOrder>(())
        .entries
        .iter()
        .find(|e| e.page == PageRef::Drawn(page))
        .map(|e| e.folio.clone())?;
    Some(match q.get::<RepAnchorCell>(rep).as_ref() {
        Some(cell) => format!("{folio}-{cell}"),
        None => folio,
    })
}

/// The representation that draws a plugged input (doc 11 §3.4 rule 10): the one that draws the channel's pin (a card's
/// cell, a box), else the module's main representation; `None` while the module is drawn nowhere.
pub fn input_rep(q: &Q, channel: Id<Channel>) -> Option<Id<Representation>> {
    let c = q.table::<Channel>().get(channel)?.clone();
    let by_pin = match c.binding {
        Some(Endpoint::Cp(f, idx)) => crate::cp_rep(q, f, idx),
        _ => None,
    };
    by_pin.or_else(|| *q.get::<MainRep>(c.module))
}

/// The automatic function text of a device (FR-DEV-011 as built, doc 11 §3.4 rule 10): its own; for a mounted
/// cylinder sensor without one, the actuator's text, else its tag, and the position ("Clamp 1 retracted", "Klem 1
/// ingetrokken"); for a valve set spare without one, "Spare" ("Reserve", doc 11 §8.4 rule 14); in every language of the
/// derivation's words. The path's function text is not built.
pub fn auto_function_text(q: &Q, device: Id<Device>) -> MlText {
    let own = q
        .devices()
        .get(device)
        .map(|d| d.function_text.clone())
        .unwrap_or_default();
    if !own.is_empty() {
        return own;
    }
    let Some(Mount {
        actuator,
        at: Some(at),
        ..
    }) = mount_of(q, device)
    else {
        let spare = (q.devices().get(device)).is_some_and(|d| d.state == ew_schema::DeviceState::Spare)
            && !crate::valve_functions(q, device).is_empty();
        return if spare {
            crate::text::in_languages(&text!("valve-spare"))
        } else {
            own
        };
    };
    let actuator_text = q
        .devices()
        .get(actuator)
        .map(|d| d.function_text.clone())
        .unwrap_or_default();
    let name: ew_l10n::TextArg = if actuator_text.is_empty() {
        short_tag(q, actuator).into()
    } else {
        ew_l10n::TextArg::Ml(actuator_text)
    };
    crate::text::in_languages(&text!(
        "sensor-function-text",
        name,
        crate::text::sensor_position(&at)
    ))
}

/// One free input of a station (doc 10 §3.3 item 3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FreeInput {
    /// The station.
    pub station: Id<Device>,
    /// The module.
    pub module: Id<Device>,
    /// The channel.
    pub channel: Id<Channel>,
    /// Its number on the module.
    pub number: u16,
    /// Its address text ("I4.1"); empty when it does not resolve.
    pub address: String,
}

/// The station that holds the valve driving `actuator` (the valve whose tracked target it is), the first by tag
/// order; `None` without one.
pub fn driving_station(q: &Q, actuator: Id<Device>) -> Option<Id<Device>> {
    let mut found: Vec<(String, Id<Device>)> = driving_valves(q, actuator)
        .into_iter()
        .filter_map(|v| station_of(q, v))
        .map(|s| (short_tag(q, s), s))
        .collect();
    found.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    found.first().map(|(_, s)| *s)
}

/// The valves whose tracked target is `actuator` ([`crate::tracked_target`]), in tag order.
pub fn driving_valves(q: &Q, actuator: Id<Device>) -> Vec<Id<Device>> {
    q.get::<DrivenBy>(()).get(&actuator).cloned().unwrap_or_default()
}

/// `driven_by()`: by actuator, the valves whose tracked target it is, in natural tag order. Cold: it walks every
/// valve's lines.
#[derive(Debug)]
pub struct DrivenBy;

impl Query for DrivenBy {
    type Key = ();
    type Value = BTreeMap<Id<Device>, Vec<Id<Device>>>;
    const FAMILY: &'static str = "driven_by";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, _: &()) -> Arc<BTreeMap<Id<Device>, Vec<Id<Device>>>> {
        let mut valves: Vec<Id<Device>> = q
            .functions()
            .iter()
            .filter(|(_, f)| {
                q.fndefs()
                    .get(f.def)
                    .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Valve)
            })
            .filter_map(|(_, f)| f.device)
            .collect();
        valves.sort();
        valves.dedup();
        let mut out: BTreeMap<Id<Device>, Vec<(String, Id<Device>)>> = BTreeMap::new();
        for v in valves {
            if let Some(t) = crate::tracked_target(q, v) {
                out.entry(t).or_default().push((short_tag(q, v), v));
            }
        }
        Arc::new(
            out.into_iter()
                .map(|(a, mut list)| {
                    list.sort_by(|x, y| ew_mltext::natural_cmp(&x.0, &y.0).then(x.1.cmp(&y.1)));
                    (a, list.into_iter().map(|(_, v)| v).collect())
                })
                .collect(),
        )
    }
}

/// The free inputs of the project in the order offered (doc 10 §3.3 items 3 and 4): those of `first` (the station
/// that holds the valve driving the sensor's actuator), then the other stations' by tag; within a station by address,
/// else by module order and channel number. A free input is a channel of kind `di`, or `multi_function` in mode `di`,
/// without a stored state Reserved or Deactivated, without a target, and whose pin of its own module no wire reaches.
pub fn free_inputs(q: &Q, first: Option<Id<Device>>) -> Vec<FreeInput> {
    let mut list: Vec<(String, Id<Device>)> = stations(q).into_iter().map(|s| (short_tag(q, s), s)).collect();
    list.sort_by(|a, b| {
        (Some(a.1) != first)
            .cmp(&(Some(b.1) != first))
            .then_with(|| ew_mltext::natural_cmp(&a.0, &b.0))
            .then(a.1.cmp(&b.1))
    });
    let channels = q.table::<Channel>();
    let mut out = Vec::new();
    for (_, station) in list {
        let cfg = q
            .devices()
            .get(station)
            .and_then(|d| d.aspects.plc_station.as_ref().map(|s| s.config_project));
        let Some(cfg) = cfg else { continue };
        let mut found: Vec<(Option<ew_plcaddr::PlcAddress>, usize, FreeInput)> = Vec::new();
        for (order, m) in q.get::<ModuleOrder>(cfg).iter().enumerate() {
            if station_of(q, m.module) != Some(station) {
                continue;
            }
            let targets = q.get::<ChannelTargets>(m.module);
            let addresses = q.get::<ChannelAddresses>(m.module);
            for t in targets.iter() {
                let Some(c) = channels.get(t.channel) else {
                    continue;
                };
                let input = match c.kind {
                    ChannelKind::Di => true,
                    ChannelKind::MultiFunction => c.mode == Some(PortMode::Di),
                    _ => false,
                };
                let held = matches!(c.state, Some(ChannelState::Reserved | ChannelState::Deactivated));
                if !input || held || t.function.is_some() || crate::plc::own_pin_wired(q, m.module, c) {
                    continue;
                }
                let (canonical, address) =
                    match addresses.iter().find(|e| e.channel == c.id).map(|e| &e.address) {
                        Some(ChannelAddr::At { address, text }) => (Some(*address), text.clone()),
                        _ => (None, String::new()),
                    };
                found.push((
                    canonical,
                    order,
                    FreeInput {
                        station,
                        module: m.module,
                        channel: c.id,
                        number: c.number,
                        address,
                    },
                ));
            }
        }
        // By address; an input without one after the addressed, by module order and number.
        found.sort_by(|a, b| {
            (a.0.is_none(), a.0, a.1, a.2.number).cmp(&(b.0.is_none(), b.0, b.1, b.2.number))
        });
        out.extend(found.into_iter().map(|(_, _, f)| f));
    }
    out
}

/// Where a mark stands (doc 11 §3.4 rule 3): its page, its insertion point and its orientation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MarkPlace {
    /// The page of the actuator's main representation.
    pub page: Id<Page>,
    /// The insertion point (the middle of the mark's foot), on the page's grid.
    pub pos: Pt2,
    /// The orientation.
    pub orient: Orient2,
}

/// The unit vector of a direction.
fn unit(d: &Dir4) -> (i64, i64) {
    match d {
        Dir4::Up => (0, -1),
        Dir4::Right => (1, 0),
        Dir4::Down => (0, 1),
        Dir4::Left | Dir4::Unknown(_) => (-1, 0),
    }
}

/// `sensor_mark_place(actuator, at)` (doc 11 §3.4 rule 3): the derived place of the mark of a sensor at `at` drawn
/// with `mark` beside the actuator's main representation, on its fluid page; `None` when the actuator is drawn on no
/// fluid page (or the point overflows).
///
/// - **The side**: the actuator's outline (its symbol's graphics, turned) on the side opposite the direction of port
///   A, the first `consumer` port of its main function (port B the second); when port B points the other way, and
///   without a port, the side that is the outline's top as the symbol is drawn before turning.
/// - **Along the side**: the retracted mark centred on port A, the extended on port B; with one port the extended
///   half a mark inside the outline's far end; with ports less than a mark and a grid step apart (or none), the two
///   half a mark inside the outline's ends, the retracted at port A's.
/// - **Away from it**: the foot one grid step beyond the outline and beyond the actuator's shown tag and function
///   text where it runs along the side and its box lies across the marks' span there (each box as
///   [`crate::drive_column`]'s fit takes it: an em high, 0.6 em per character wide, on the side of its anchor its
///   alignment and the turn put it), rounded outward to the page's grid. A text that runs away from the side (the level
///   tag beside a standing cylinder) lifts no mark: its length would push the marks to the neighbour. An intermediate
///   mark one row further out (the mark's height and a grid step), placed at `n / (k + 1)` of the way from the
///   retracted to the extended place, `k` the highest intermediate the actuator holds (at least `n`).
/// - **The orientation**: the square away from the actuator (`R0` above it, `R90` right, `R180` below, `R270`
///   left), its texts towards port A's end for the retracted mark and towards the other end for the others, mirrored
///   where they would point the other way.
pub fn sensor_mark_place(
    q: &Q,
    actuator: Id<Device>,
    at: &SensorPosition,
    mark: &SymbolDef,
) -> Option<MarkPlace> {
    let rid = (*q.get::<MainRep>(actuator))?;
    let rep = q.reps().get(rid)?;
    if rep.rep_type != RepType::Fluid {
        return None;
    }
    let symbol = &q.symbols().get(rep.symbol)?.item;
    let grid = page_grid(q, rep.page);
    let step = i64::try_from(grid.num() / grid.den()).ok()?.max(1);
    let (lo, hi) = symbol.graphic_bounds()?;
    let corners: Vec<Pt2> = [lo, hi, Pt2::new(lo.x, hi.y), Pt2::new(hi.x, lo.y)]
        .into_iter()
        .map(|p| rep_point(rep, grid, p))
        .collect::<Option<_>>()?;
    // Ports A and B: the main function's consumer ports in CP order, where the representation draws them.
    let ports: Vec<(Pt2, Option<Dir4>)> = (*q.get::<MainFunction>(actuator))
        .map(|main| {
            q.get::<FunctionCps>(main)
                .iter()
                .filter(|c| c.port_role == Some(FluidPortRole::Consumer))
                .filter_map(|c| rep_cp_end(rep, symbol, grid, main, c.idx))
                .take(2)
                .collect()
        })
        .unwrap_or_default();
    let top = oriented_dir(&Dir4::Up, rep.orient).unwrap_or(Dir4::Up);
    let out = match (
        ports.first().and_then(|p| p.1.clone()),
        ports.get(1).and_then(|p| p.1.clone()),
    ) {
        (Some(a), Some(b)) if unit(&a) == neg(unit(&b)) => top,
        (Some(a), _) => opposite(&a),
        (None, _) => top,
    };
    let (ox, oy) = unit(&out);
    let vertical = ox == 0;
    let along = |p: Pt2| if vertical { p.x.0 } else { p.y.0 };
    let away = |p: Pt2| p.x.0 * ox + p.y.0 * oy;
    let a0 = corners.iter().map(|p| along(*p)).min()?;
    let a1 = corners.iter().map(|p| along(*p)).max()?;
    let (mlo, mhi) = mark.graphic_bounds()?;
    let mark_w = mhi.x.0 - mlo.x.0;
    let mark_h = mhi.y.0 - mlo.y.0;
    let half = mark_w / 2;
    // Along the side.
    let (retracted, extended) = match ports.as_slice() {
        [a, b, ..] if (along(a.0) - along(b.0)).abs() >= mark_w + step => (along(a.0), along(b.0)),
        [a] => {
            let pa = along(a.0);
            let far = if pa - a0 <= a1 - pa { a1 - half } else { a0 + half };
            (pa, far)
        }
        [a, ..] => {
            let pa = along(a.0);
            if pa - a0 <= a1 - pa {
                (a0 + half, a1 - half)
            } else {
                (a1 - half, a0 + half)
            }
        }
        [] => (a0 + half, a1 - half),
    };
    // Away from the actuator: beyond the outline and its shown tag and function text on that side, a text counted
    // where it runs along the side and its box lies across the marks' span there (a tag beside the outline, and one
    // that runs away from the side, does not lift them).
    let marks = (
        retracted.min(extended).saturating_sub(half),
        retracted.max(extended).saturating_add(half),
    );
    let mut reach = corners.iter().map(|p| away(*p)).max()?;
    // The tag as the page prints it (its location where it differs from the page's).
    let tag = (*q.get::<crate::DisplayedTag>((actuator, rep.page))).clone();
    let function = crate::printed_text(q, &auto_function_text(q, actuator)).to_owned();
    let function = crate::text_with_value(q, rep, symbol, actuator, &function);
    for (i, slot) in symbol.text_slots.iter().enumerate() {
        let Ok(i) = u16::try_from(i) else { continue };
        if !slot_shown(rep, symbol, i) || crate::slot_quiet(q, rep, i) {
            continue;
        }
        // The box as the fit of Drive a cylinder takes it.
        let found = match slot.kind {
            SlotKind::Tag if !tag.is_empty() => crate::drive_column::slot_box(q, rep, symbol, i, &tag),
            SlotKind::FunctionText if !function.text.is_empty() => {
                crate::drive_column::field_box(q, rep, symbol, i, &function, &tag)
            }
            _ => None,
        };
        let Some((b, upward)) = found else {
            continue;
        };
        // The marks above or below: a level text runs along their side; beside: one that reads upward.
        if upward == vertical {
            continue;
        }
        let (lo, hi) = (b.min(), b.max());
        if crate::drive_column::spans_overlap((along(lo), along(hi)), marks) {
            reach = reach.max(away(lo)).max(away(hi));
        }
    }
    let row = match at {
        SensorPosition::Intermediate(_) => mark_h + step,
        _ => 0,
    };
    let foot = reach + step + row;
    let place_along = match at {
        SensorPosition::Retracted | SensorPosition::Unknown(_) => retracted,
        SensorPosition::Extended => extended,
        SensorPosition::Intermediate(n) => {
            let k = sensors_of(q, actuator)
                .iter()
                .filter_map(|m| match m.at {
                    Some(SensorPosition::Intermediate(j)) => Some(j),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                .max(*n);
            let (n, k) = (i64::from(*n), i64::from(k));
            retracted + (extended - retracted) * n / (k + 1)
        }
    };
    // The page coordinates, on the grid: along to the nearest position, away rounded outward.
    let along_c = grid.at(grid.snap(Nm(place_along)))?.0;
    let away_c = outward(grid, foot, if vertical { oy } else { ox })?;
    let pos = if vertical {
        Pt2::new(Nm(along_c), Nm(away_c))
    } else {
        Pt2::new(Nm(away_c), Nm(along_c))
    };
    // Texts towards port A's end for the retracted mark, towards the other end for the others.
    let towards_a = (retracted - extended).signum();
    let towards_a = if towards_a == 0 { -1 } else { towards_a };
    let wanted = if matches!(at, SensorPosition::Retracted) {
        towards_a
    } else {
        -towards_a
    };
    let turns = match out {
        Dir4::Up | Dir4::Unknown(_) => 0,
        Dir4::Right => 1,
        Dir4::Down => 2,
        Dir4::Left => 3,
    };
    let plain = Orient2::from_parts(false, turns);
    let text_dir = plain.apply(Pt2::new(Nm(1), Nm(0)));
    let text_sign = if vertical { text_dir.x.0 } else { text_dir.y.0 };
    let orient = Orient2::from_parts(text_sign != wanted, turns);
    Some(MarkPlace {
        page: rep.page,
        pos,
        orient,
    })
}

/// A sensor at its position, as a row of the actuator list prints it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SensorCell {
    /// The position; `None` for a link without one.
    pub at: Option<SensorPosition>,
    /// The sensor.
    pub sensor: Id<Device>,
    /// Its tag ("-201B1").
    pub tag: String,
    /// Its input.
    pub input: Option<SensorInput>,
    /// The input as the list's input cell prints it, in every language (doc 11 §8.2): its address alone ("I0.3"),
    /// the terminals it leaves this project at ([`leaves_at`]: "to -X101:4"), "not connected" without either.
    pub input_text: MlText,
    /// How the signal reaches that input, in every language ([`through_words`]); empty without an input.
    pub through: MlText,
}

/// One row of the actuator list and the Actuator table (doc 11 §8.2, FR-FLU-036).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActuatorRow {
    /// The actuator.
    pub device: Id<Device>,
    /// Its tag.
    pub tag: String,
    /// Its function text (FR-DEV-011 as built).
    pub function_text: MlText,
    /// Its part's number; empty without.
    pub part: String,
    /// The valves whose tracked target it is, in tag order.
    pub valves: Vec<Id<Device>>,
    /// Their tags, joined by ", ".
    pub valve_text: String,
    /// Their outputs by solenoid ("14 Q0.0 / 12 Q0.1"), the valves' joined by ", ".
    pub outputs: String,
    /// Its sensors in position order (retracted, intermediates, extended).
    pub sensors: Vec<SensorCell>,
    /// The tubes at its ports with their size ("A 201.3 6×4"), joined by ", ".
    pub tubes: String,
    /// The page of its main representation.
    pub page: Option<Id<Page>>,
    /// Where it is drawn ("201-C4"); empty when it is drawn nowhere.
    pub place: String,
}

impl ActuatorRow {
    /// The sensor at `at`.
    pub fn at(&self, at: &SensorPosition) -> Option<&SensorCell> {
        self.sensors.iter().find(|s| s.at.as_ref() == Some(at))
    }
}

/// Where a sensor's electrical symbol is drawn ("105-C4"): the place of its electrical function's representation, the
/// first by ID where it has several; `None` while it is drawn nowhere. The one choice of that symbol for the input's
/// words, the sensor's Input row and Draw sensor's refusal.
pub fn electrical_place(q: &Q, sensor: Id<Device>) -> Option<String> {
    electrical_function(q, sensor)
        .and_then(|f| q.idx().reps_of_function(f).min())
        .and_then(|r| rep_place_text(q, r))
}

/// The socket of a channel a sensor is plugged into (doc 11 §8.4 rule 16): its module and the pin the module's part gives
/// the channel ([`crate::channel_pin`]), else the channel's designation: "-201K1-K1:X1"; the module alone where neither
/// names one. The one name of it on the page, in Properties, in the actuator list and, beside the sensor `other` at the
/// line's other end ([`crate::end_tag`]), in the cable overview.
pub fn socket_text(q: &Q, channel: Id<Channel>, other: Option<Id<Device>>) -> String {
    let Some(c) = q.table::<Channel>().get(channel).cloned() else {
        return String::new();
    };
    let pin = crate::module_part(q, c.module)
        .and_then(|(_, plc)| crate::channel_pin(plc.pin_of.as_ref()?, c.number))
        .or_else(|| {
            let texts = q.get::<crate::ChannelTexts>(c.module);
            texts.iter().find(|(id, _)| *id == channel)?.1.designation.clone()
        });
    let module = crate::end_tag(q, c.module, other);
    match pin {
        Some(pin) => format!("{module}:{pin}"),
        None => module,
    }
}

/// The terminals at which the signal of a sensor without an input leaves this project ("-X101:4"; doc 11 §3.4 rule 8),
/// as [`wired_terminals`] names them: those of each pin of its electrical symbol whose potential no definition and no
/// role names (a supply is no signal), that passes a strip's terminal, and on which nothing but terminals and the
/// sensor stands. Empty where every pin ends before a strip or on a device of this project, and while a pin that
/// takes a wire has none: that pin may be the signal.
pub fn leaves_at(q: &Q, sensor: Id<Device>) -> Vec<String> {
    let Some(f) = electrical_function(q, sensor) else {
        return Vec::new();
    };
    let partition = q.get::<crate::PotentialPartition>(());
    let functions = q.functions();
    let leaves = |idx: u16| {
        let Some(p) = partition.potential_at(crate::CpRef::new(f, idx).key()) else {
            return false;
        };
        if !p.defs.is_empty() || q.get::<crate::PotentialAttrsOf>(p.id).ptype.is_some() {
            return false;
        }
        let mut on_strip = false;
        let ends = (p.cps.iter())
            .filter(|cp| cp.function != f)
            .filter_map(|cp| functions.get(cp.function))
            .all(|other| {
                let device = other.device.and_then(|d| q.devices().get(d));
                on_strip |= device.is_some_and(|d| d.aspects.terminal.is_some());
                device.is_none()
                    || (q.fndefs().get(other.def))
                        .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Terminal)
            });
        ends && on_strip
    };
    let wired: Vec<u16> = (q.idx().connected_cps_of_function(f).into_iter())
        .map(|(idx, _)| idx)
        .collect();
    let open = |cp: &crate::Cp| {
        cp.physical
            && !cp.optional
            && !cp.unused
            && cp.discipline == ew_schema::Discipline::Electrical
            && !wired.contains(&cp.idx)
    };
    if q.get::<FunctionCps>(f).iter().any(open) {
        return Vec::new();
    }
    let out: Vec<u16> = wired.into_iter().filter(|idx| leaves(*idx)).collect();
    wired_terminals(q, f, &out)
}

/// The input of a sensor in words (doc 11 §8.2), in every language.
pub fn input_words(q: &Q, sensor: Id<Device>, input: Option<&SensorInput>) -> MlText {
    let Some(input) = input else {
        let at = leaves_at(q, sensor);
        return crate::text::in_languages(&if at.is_empty() {
            text!("sensor-input-none")
        } else {
            text!("sensor-input-leaves", at.join(", "))
        });
    };
    let address = channel_address_text(q, input.channel).unwrap_or_else(|| "?".to_owned());
    let t = match input.way {
        SensorWay::Plugged => text!(
            "sensor-input-plugged",
            address,
            socket_text(q, input.channel, None)
        ),
        SensorWay::Wired => match electrical_place(q, sensor) {
            Some(place) => text!("sensor-input-wired", address, place),
            None => return crate::langs(&address, &address),
        },
    };
    crate::text::in_languages(&t)
}

/// How a sensor's signal reaches its input (doc 11 §8.2), in every language: "plugged into -201K1-K1:X1" for a plugged
/// sensor, with its connecting cable where its part names one ("with SC-M8-5"); for a wired one the cable its wires are
/// cores of ([`wired_cables`]: "by -104W2"), then the terminals its electrical symbol's wires land on
/// ([`wired_terminals`]: "through -X1041:3,4,5"), or "wired directly" where they land on none; empty without an input.
pub fn through_words(q: &Q, sensor: Id<Device>, input: Option<&SensorInput>) -> MlText {
    let Some(input) = input else {
        return MlText::default();
    };
    let t = match input.way {
        SensorWay::Plugged => {
            let socket = socket_text(q, input.channel, None);
            let cables = connecting_cables(q, sensor);
            if cables.is_empty() {
                text!("sensor-through-plugged", socket)
            } else {
                text!("sensor-through-plugged-with", socket, cables.join(", "))
            }
        }
        SensorWay::Wired => {
            let strips = electrical_function(q, sensor).map(|f| {
                let pins: Vec<u16> = q.get::<FunctionCps>(f).iter().map(|cp| cp.idx).collect();
                wired_terminals(q, f, &pins)
            });
            let (cables, strips) = (
                wired_cables(q, sensor).join(", "),
                strips.unwrap_or_default().join(", "),
            );
            match (cables.is_empty(), strips.is_empty()) {
                (true, true) => text!("sensor-through-direct"),
                (true, false) => text!("sensor-through-terminals", strips),
                (false, true) => text!("sensor-through-lead-direct", cables),
                (false, false) => text!("sensor-through-lead", cables, strips),
            }
        }
    };
    crate::text::in_languages(&t)
}

/// The numbers of the cables among what a sensor's parts bring with them: its connecting cable.
pub fn connecting_cables(q: &Q, sensor: Id<Device>) -> Vec<String> {
    (q.get::<crate::PartAccessories>(sensor).iter())
        .filter(|a| {
            q.parts()
                .get(a.part.copy)
                .is_some_and(|c| c.item.kind == ew_schema::PartKind::Cable)
        })
        .map(|a| crate::printed_number(q, &a.part))
        .collect()
}

/// The tags of the cables whose cores the wires at a sensor's electrical symbol are, in tag order: its lead.
fn wired_cables(q: &Q, sensor: Id<Device>) -> Vec<String> {
    let Some(f) = electrical_function(q, sensor) else {
        return Vec::new();
    };
    let cables: std::collections::BTreeSet<Id<Device>> = (q.idx().connected_cps_of_function(f).into_iter())
        .flat_map(|(_, connections)| connections)
        .filter_map(|c| match q.connections().get(c)?.kind {
            ew_schema::ConnectionKind::Core(core) => Some(q.conductors().get(core)?.cable),
            _ => None,
        })
        .collect();
    let mut tags: Vec<String> = cables.into_iter().map(|c| short_tag(q, c)).collect();
    tags.sort_by_cached_key(|t| ew_mltext::natural_key(t));
    tags
}

/// The terminals the pins `pins` of a sensor's electrical function `f` are wired to, one text per strip in the strips' tag order, each with its
/// terminals in the strip's order ("-X1041:3,4,5"). Its wires are followed through junctions, interruption-point
/// pairs, cable cores and plugs (a pin of a function of contact kind terminal that stands on no strip) to the first
/// terminal of a strip on each way; never through a terminal, a bridge or any other device.
fn wired_terminals(q: &Q, f: Id<Function>, pins: &[u16]) -> Vec<String> {
    use crate::stitch::{EdgeKind, Level};
    let devices = q.devices();
    let functions = q.functions();
    let strip_terminal = |function: Id<Function>| {
        let device = functions.get(function)?.device?;
        devices.get(device)?.aspects.terminal.as_ref()
    };
    let plug = |function: Id<Function>| {
        strip_terminal(function).is_none()
            && (functions.get(function))
                .and_then(|x| q.fndefs().get(x.def))
                .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Terminal)
    };
    let graph = q.get::<crate::StitchGraphQ>(());
    let mut next: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for e in graph.edges.iter().filter(|e| match &e.kind {
        EdgeKind::Short { function, .. } => plug(*function),
        _ => e.level == Level::Net,
    }) {
        next.entry(e.a).or_default().push(e.b);
        next.entry(e.b).or_default().push(e.a);
    }
    let mut seen: std::collections::BTreeSet<usize> = (pins.iter())
        .filter_map(|idx| graph.node_of(crate::CpRef::new(f, *idx).key()))
        .collect();
    let mut queue: Vec<usize> = seen.iter().copied().collect();
    let mut by_strip: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
    while let Some(n) = queue.pop() {
        for t in (graph.nodes[n].members.iter())
            .filter_map(|m| crate::CpRef::of(*m))
            .filter_map(|cp| strip_terminal(cp.function))
        {
            let entry = (t.seq, t.designation.to_string());
            let list = by_strip.entry(short_tag(q, t.strip)).or_default();
            if !list.contains(&entry) {
                list.push(entry);
            }
        }
        for m in next.get(&n).into_iter().flatten() {
            if seen.insert(*m) {
                queue.push(*m);
            }
        }
    }
    by_strip
        .into_iter()
        .map(|(strip, mut terminals)| {
            terminals.sort();
            let names: Vec<String> = terminals.into_iter().map(|(_, d)| d).collect();
            format!("{strip}:{}", names.join(","))
        })
        .collect()
}

/// `actuator_rows()` (doc 11 §8.2): one row per actuator ([`is_actuator`]) in the order of its main representation's
/// page ([`DrawnPageOrder`]: the rows feed the report pagination), then its tag; an actuator drawn nowhere last. Memo.
#[derive(Debug)]
pub struct ActuatorRows;

impl Query for ActuatorRows {
    type Key = ();
    type Value = Vec<ActuatorRow>;
    const FAMILY: &'static str = "actuator_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<ActuatorRow>> {
        let order = q.get::<DrawnPageOrder>(());
        let tubes = q.get::<crate::TubeRows>(());
        let joints = crate::joints(q);
        let mut rows: Vec<(usize, ActuatorRow)> = Vec::new();
        for (device, _) in q.devices().iter() {
            if !is_actuator(q, device) {
                continue;
            }
            let rep = *q.get::<MainRep>(device);
            let page = rep.and_then(|r| q.reps().get(r).map(|r| r.page));
            let pos = page
                .and_then(|p| order.position(PageRef::Drawn(p)))
                .unwrap_or(usize::MAX);
            let valves = driving_valves(q, device);
            let valve_text = valves
                .iter()
                .map(|v| short_tag(q, *v))
                .collect::<Vec<_>>()
                .join(", ");
            let outputs = valves
                .iter()
                .filter_map(|v| {
                    let f = crate::valve_function(q, *v)?;
                    let texts = q.get::<crate::PlcAddressText>(f);
                    let by_solenoid: Vec<String> =
                        texts.solenoids.iter().map(|(d, t)| format!("{d} {t}")).collect();
                    match (by_solenoid.is_empty(), &texts.text) {
                        (false, _) => Some(by_solenoid.join(" / ")),
                        (true, Some(t)) => Some(t.clone()),
                        (true, None) => None,
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let sensors = sensors_of(q, device)
                .into_iter()
                .map(|m| {
                    let input = sensor_input(q, m.sensor);
                    SensorCell {
                        at: m.at,
                        sensor: m.sensor,
                        tag: short_tag(q, m.sensor),
                        input_text: match &input {
                            Some(i) => {
                                let address =
                                    channel_address_text(q, i.channel).unwrap_or_else(|| "?".to_owned());
                                crate::langs(&address, &address)
                            }
                            None => {
                                let at = leaves_at(q, m.sensor);
                                crate::text::in_languages(&if at.is_empty() {
                                    text!("sensor-input-none")
                                } else {
                                    text!("sensor-input-to", at.join(", "))
                                })
                            }
                        },
                        through: through_words(q, m.sensor, input.as_ref()),
                        input,
                    }
                })
                .collect();
            let behind = behind_joints(q, &joints, device);
            // The actuator's port the end `end` brings its tube to.
            let port_of = |end: &crate::TubeEnd| {
                if end.device == Some(device) {
                    return Some(end.port.clone());
                }
                let far =
                    |b: &&(String, Id<Device>, crate::CpRef)| end.device == Some(b.1) && end.at != b.2.key();
                behind.iter().find(far).map(|b| b.0.clone())
            };
            let tube_text = tubes
                .iter()
                .flat_map(|t| [(&t.from, t), (&t.to, t)])
                .filter_map(|(end, t)| Some((port_of(end)?, t)))
                .map(|(port, t)| {
                    let size = match (&t.props.od, &t.props.id) {
                        (Some(od), Some(id)) => {
                            format!(" {}×{}", crate::mm_micro(od.value), crate::mm_micro(id.value))
                        }
                        _ => String::new(),
                    };
                    let name = if t.tag.is_empty() {
                        t.from.text.clone() + " → " + &t.to.text
                    } else {
                        t.tag.clone()
                    };
                    format!("{port} {name}{size}")
                })
                .collect::<Vec<_>>()
                .join(", ");
            rows.push((
                pos,
                ActuatorRow {
                    device,
                    tag: short_tag(q, device),
                    function_text: auto_function_text(q, device),
                    part: crate::part_number(q, device),
                    valves,
                    valve_text,
                    outputs,
                    sensors,
                    tubes: tube_text,
                    page,
                    place: rep.and_then(|r| rep_place_text(q, r)).unwrap_or_default(),
                },
            ));
        }
        rows.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| ew_mltext::natural_cmp(&a.1.tag, &b.1.tag))
                .then(a.1.device.cmp(&b.1.device))
        });
        Arc::new(rows.into_iter().map(|(_, r)| r).collect())
    }
}

/// The devices that stand in the ports of `device` or hold it by a joint, each with the port of `device` it is at and
/// its own end there, and what stands on in those in turn (a flow control on a nipple): the tube the fitter brings to
/// the port leaves one of their other ports (doc 11 §2.8 rule 9).
fn behind_joints(
    q: &Q,
    joints: &[crate::Joint],
    device: Id<Device>,
) -> Vec<(String, Id<Device>, crate::CpRef)> {
    let at = |cp: crate::CpRef| crate::port_device(q, cp);
    let sides = |d: Id<Device>| {
        joints
            .iter()
            .flat_map(|j| [(j.end, j.port), (j.port, j.end)])
            .filter(move |(own, _)| at(*own) == Some(d))
    };
    let mut out: Vec<(String, Id<Device>, crate::CpRef)> = Vec::new();
    let mut todo: Vec<(String, crate::CpRef)> = sides(device)
        .map(|(own, other)| (crate::port_name(q, own), other))
        .collect();
    while let Some((port, there)) = todo.pop() {
        let Some(d) = at(there).filter(|d| *d != device && out.iter().all(|(_, x, _)| x != d)) else {
            continue;
        };
        todo.extend(
            sides(d)
                .filter(|(own, _)| *own != there)
                .map(|(_, other)| (port.clone(), other)),
        );
        out.push((port, d, there));
    }
    out
}

fn neg(v: (i64, i64)) -> (i64, i64) {
    (-v.0, -v.1)
}

fn opposite(d: &Dir4) -> Dir4 {
    match d {
        Dir4::Up => Dir4::Down,
        Dir4::Down => Dir4::Up,
        Dir4::Left => Dir4::Right,
        Dir4::Right | Dir4::Unknown(_) => Dir4::Left,
    }
}

/// The page coordinate of the away distance `away` along the axis whose outward sign is `sign`, rounded outward to
/// the grid (a coordinate at least `away` out).
fn outward(grid: Grid, away: i64, sign: i64) -> Option<i64> {
    let c = away.checked_mul(sign)?;
    let mut k = grid.snap(Nm(c));
    let mut at = grid.at(k)?.0;
    if at.checked_mul(sign)? < away {
        k = k.checked_add(sign)?;
        at = grid.at(k)?.0;
    }
    Some(at)
}
