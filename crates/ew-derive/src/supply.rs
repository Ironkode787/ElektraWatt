// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What feeds a potential, what an output gives, the name of a conductor, and the devices no supply reaches (doc 08
//! §14.4 to §14.6): the facts the window, the check and a wire's Properties say in words. The flow itself is `flow.rs`;
//! what stands at a place and the terminals a missing supply comes in at are the session's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::natural_cmp;
use ew_model::EndpointKey;
use ew_schema::{
    AcDc, Channel, ChannelKind, ConnectionKind, Device, Function, FunctionKind, PotentialType, TechVal, Unit,
};
use ew_units::Dec3;

use crate::channel_index::ChannelsByCp;
use crate::cps::Cp;
use crate::flow::{FlowBfs, PotentialFlow};
use crate::links::FunctionLinksOf;
use crate::names::cp_text;
use crate::nets::CpRef;
use crate::potentials::{AttrSource, Potential, PotentialId, PotentialPartition, potential_part};
use crate::query::{Policy, Query};
use crate::{DeviceTag, DrawnPageOrder, FunctionCps, PageRef, Q, RepAnchorCell};

/// Whether `t` is an earth (PE, PEN, FE).
pub(crate) fn is_earth(t: &PotentialType) -> bool {
    matches!(t, PotentialType::Pe | PotentialType::Pen | PotentialType::Fe)
}

/// Whether `t` is the type of a return or an earth (N, M, L−, PE, PEN, FE): a conductor that feeds nothing, whatever
/// voltage it states (doc 08 §14.6).
pub fn is_return(t: &PotentialType) -> bool {
    is_earth(t) || matches!(t, PotentialType::N | PotentialType::M | PotentialType::LMinus)
}

/// Whether one of the two is AC and the other DC; a side that states neither is not compared.
pub(crate) fn currents_differ(a: Option<&AcDc>, b: Option<&AcDc>) -> bool {
    matches!(
        (a, b),
        (Some(AcDc::Ac), Some(AcDc::Dc)) | (Some(AcDc::Dc), Some(AcDc::Ac))
    )
}

/// The output voltage of `device` in V (`output_voltage`: the device's own value, else its main part's).
pub(crate) fn output_voltage(q: &Q, device: Id<Device>) -> Option<Dec3> {
    match crate::part_text::tech_value(q, device, "output_voltage")? {
        TechVal::Quantity(v) if v.unit == Unit::V => Some(v.value),
        _ => None,
    }
}

/// A voltage in V, and its AC or DC where that is said.
type Stated = (Dec3, Option<AcDc>);

/// The highest voltage in V that names a conductor of direct current by a V alone (`24V`, `60V`; `230V` is a phase).
const HIGHEST_BARE_DC: Dec3 = Dec3(60_000);

/// The voltage `word` states: its number in V, AC or DC where it says one (a sign says DC), and what is left after them.
/// The one reader of a voltage in a name. `None` where it states none.
fn voltage_in(word: &str) -> Option<(Dec3, Option<AcDc>, &str)> {
    let word = word.trim();
    let bare = word.strip_prefix(['+', '-', '\u{2212}']);
    let number = bare.unwrap_or(word).trim_start();
    let end = number
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
        .unwrap_or(number.len());
    let (digits, unit) = number.split_at(end);
    let value: Dec3 = digits.replace(',', ".").parse().ok()?;
    let after = unit.trim_start().strip_prefix(['V', 'v'])?.trim_start();
    let end = after.find(|c: char| !c.is_alphabetic()).unwrap_or(after.len());
    let (current, rest) = after.split_at(end);
    let current = match current.to_uppercase().as_str() {
        "" => bare.map(|_| AcDc::Dc),
        "DC" => Some(AcDc::Dc),
        "AC" => Some(AcDc::Ac),
        // Another unit or word (`24VA`).
        _ => return None,
    };
    Some((value, current, rest))
}

/// The conductor `name` says (doc 08 §14.6 rule 7), capitals and spaces aside, by its part before a dash (`L1-EXT` is
/// `L1`, `24V-2` is `24V`): its type, and the voltage the word itself states with its current. `None` for any other name,
/// and for an earth's word before a conductor's name (`PE-0VDC`, `PE-N`), which names what runs between the two.
pub fn conductor_of_name(name: &str) -> Option<(PotentialType, Option<(Dec3, AcDc)>)> {
    let upper: String = (name.to_uppercase().replace('\u{2212}', "-").chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    let (head, tail) = head_and_tail(&upper);
    let said = conductor_of_word(head)?;
    if is_earth(&said.0) && conductor_of_word(head_and_tail(tail).0).is_some() {
        return None;
    }
    Some(said)
}

/// The word a conductor's name begins with and what follows its dash. The minus of `L-` is a dash itself: `L-`, and
/// `L--2` with a tail.
fn head_and_tail(name: &str) -> (&str, &str) {
    if name == "L-" {
        return (name, "");
    }
    if let Some(tail) = name.strip_prefix("L--") {
        return ("L-", tail);
    }
    match name.split_once('-') {
        Some((head, tail)) if !head.is_empty() && !tail.is_empty() => (head, tail),
        _ => (name, ""),
    }
}

/// [`conductor_of_name`] of one word, in capitals.
fn conductor_of_word(word: &str) -> Option<(PotentialType, Option<(Dec3, AcDc)>)> {
    use PotentialType::{Fe, L, L1, L2, L3, LMinus, LPlus, M, N, Pe, Pen};
    let ptype = match word {
        "L1" => L1,
        "L2" => L2,
        "L3" => L3,
        "L" => L,
        "N" => N,
        "PE" => Pe,
        "PEN" => Pen,
        "FE" => Fe,
        "L+" => LPlus,
        "L-" => LMinus,
        "M" => M,
        // A voltage, with nothing or its count behind it; a negative one fits no type.
        _ => {
            let (value, current, rest) = voltage_in(word)?;
            if word.starts_with('-') || !rest.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            // A V alone says no current: direct up to the highest such voltage, alternating (a phase) above it.
            let mains = current.is_none() && value > HIGHEST_BARE_DC;
            return match (value == Dec3::ZERO, mains || current == Some(AcDc::Ac)) {
                (true, true) => None,
                (true, false) => Some((M, None)),
                (false, true) => Some((L, Some((value, AcDc::Ac)))),
                (false, false) => Some((LPlus, Some((value, AcDc::Dc)))),
            };
        }
    };
    Some((ptype, None))
}

/// The name the program makes for a conductor of the type `ptype` on `voltage` V (doc 08 §14.6 rule 7); `None` for a type
/// without a word. [`conductor_of_name`] reads every one of them as the type it was made of.
pub fn name_of_conductor(ptype: &PotentialType, voltage: Option<Dec3>) -> Option<String> {
    use PotentialType::{Fe, L, L1, L2, L3, LMinus, LPlus, M, N, Pe, Pen};
    let voltage = voltage.filter(|v| *v > Dec3::ZERO);
    let word = match (ptype, voltage) {
        (LPlus, Some(v)) if v > HIGHEST_BARE_DC => return Some(format!("{v}VDC")),
        (LPlus, Some(v)) => return Some(format!("{v}V")),
        (L, Some(v)) => return Some(format!("{v}VAC")),
        (LPlus, None) => "L+",
        (L, None) => "L",
        (M, _) => "0V",
        (LMinus, _) => "L-",
        (L1, _) => "L1",
        (L2, _) => "L2",
        (L3, _) => "L3",
        (N, _) => "N",
        (Pe, _) => "PE",
        (Pen, _) => "PEN",
        (Fe, _) => "FE",
        _ => return None,
    };
    Some(word.to_owned())
}

/// The voltage the name of a pin states, in V, and its current where the name says it: `+12V`, `24 V`, `5VDC`,
/// `-12 V DC`, `24V'`. A sign says DC. `None` for a name without a voltage and for a 0 V, which is the return of its
/// circuit.
pub fn stated_voltage(name: &str) -> Option<(Dec3, Option<AcDc>)> {
    let (value, current, _) = voltage_in(name)?;
    (value > Dec3::ZERO).then_some((value, current))
}

/// Whether the output `c` is a return: it gives 0 V, or its part says nothing of what it gives and it carries one.
fn output_returns(c: &Cp) -> bool {
    match &c.output {
        Some(gives) => gives.voltage == Dec3::ZERO,
        None => c.potential_role.as_ref().is_some_and(is_return),
    }
}

/// What the pin `cp` carries, by its part or its definition.
pub(crate) fn role_at(q: &Q, cp: CpRef) -> Option<PotentialType> {
    let cps = q.get::<FunctionCps>(cp.function);
    cps.iter().find(|c| c.idx == cp.idx)?.potential_role.clone()
}

/// Whether the source output `cp` is a return ([`OutputVoltage::returns`]), also where nothing states its voltage.
pub fn is_return_output(q: &Q, cp: CpRef) -> bool {
    let cps = q.get::<FunctionCps>(cp.function);
    (cps.iter().find(|c| c.idx == cp.idx)).is_some_and(output_returns)
}

/// Whether the pin `cp` is a digital output of a PLC card whose part does not say what it gives: nothing feeds its wire,
/// and nobody says so. The supply such a pin switches is not read from the card's other pins, since a relay output's
/// is another one.
pub fn silent_channel(q: &Q, cp: CpRef) -> bool {
    let channels = q.get::<ChannelsByCp>(());
    // A channel may also be bound to what it switches (a coil): the pin meant is the card's own.
    let card = q.functions().get(cp.function).and_then(|f| f.device);
    let digital = |c: &Channel| c.kind == ChannelKind::Do && Some(c.module) == card;
    (channels.at_cp(cp.function, cp.idx)).any(|c| q.table::<Channel>().get(c).is_some_and(|c| digital(c)))
        && (q.get::<FunctionCps>(cp.function).iter())
            .any(|c| c.idx == cp.idx && c.pin.is_some() && !c.source_output)
}

/// The voltage the output `c` itself says: what its part's pin gives, else what its name states.
fn own_voltage(c: &Cp) -> Option<Stated> {
    let named = stated_voltage(&c.designation);
    match c.output.as_ref().filter(|gives| gives.voltage > Dec3::ZERO) {
        Some(gives) => {
            let current = gives.ac_dc.clone().or(named.and_then(|(_, current)| current));
            Some((gives.voltage, current))
        }
        None => named,
    }
}

/// What a source's output gives: see [`output_at`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OutputVoltage {
    /// The voltage in V.
    pub voltage: Dec3,
    /// AC or DC, where something says it.
    pub ac_dc: Option<AcDc>,
    /// Whether it is a return, which has the voltage of its circuit.
    pub returns: bool,
    /// What it is read from: a pin ([`AttrSource::OutputPin`]) or the device's Output voltage ([`AttrSource::Output`]).
    pub source: AttrSource,
}

/// What the source output `cp` gives (doc 08 §14.6 rule 1 and §14.13), the one answer for every reader: what its part's
/// pin gives, else the voltage its name states, else its device's Output voltage. A return without a voltage in its name
/// has that of its circuit: of the outputs beside it, else its device's Output voltage, else, where it carries M or L−,
/// the highest the names of the pins that carry L+ state; one of several AC returns has none where the outputs differ.
/// DC at a pin that carries L+, L− or M, AC at one that carries L, a phase or N, else as what it gives or its name says.
/// `None` where nothing states a voltage.
pub fn output_at(q: &Q, cp: CpRef) -> Option<OutputVoltage> {
    let cps = q.get::<FunctionCps>(cp.function);
    let point = cps.iter().find(|c| c.idx == cp.idx)?;
    let device = q.functions().get(cp.function)?.device;
    let returns = output_returns(point);
    let current = said_current(point);
    let of = |voltage, ac_dc, source| OutputVoltage {
        voltage,
        ac_dc,
        returns,
        source,
    };
    // The device whose circuit a return closes.
    let circuit = device.filter(|_| returns);
    let direct = matches!(
        point.potential_role,
        Some(PotentialType::M | PotentialType::LMinus)
    );
    let beside = || circuit.map_or(Ok(None), |d| circuit_voltage(q, d, current.as_ref()));
    let found = if let Some((voltage, said)) = own_voltage(point) {
        of(voltage, said, AttrSource::OutputPin(cp))
    } else if let Some(beside) = beside().ok()? {
        beside
    } else if let Some(voltage) = device.and_then(|d| output_voltage(q, d)) {
        of(voltage, None, AttrSource::Output(cp))
    } else {
        let ((voltage, said), pin) = named_plus(q, circuit.filter(|_| direct)?)?;
        of(voltage, said, AttrSource::OutputPin(pin))
    };
    Some(OutputVoltage {
        ac_dc: current.or(found.ac_dc),
        returns,
        ..found
    })
}

/// AC or DC by the type `t` of a conductor.
pub(crate) fn current_of(t: &PotentialType) -> Option<AcDc> {
    use PotentialType::{L, L1, L2, L3, LMinus, LPlus, M, N};
    match t {
        LPlus | LMinus | M => Some(AcDc::Dc),
        L | L1 | L2 | L3 | N => Some(AcDc::Ac),
        _ => None,
    }
}

/// AC or DC by what the pin `c` carries, else by what its part's pin gives.
fn said_current(c: &Cp) -> Option<AcDc> {
    (c.potential_role.as_ref().and_then(current_of)).or_else(|| c.output.as_ref()?.ac_dc.clone())
}

/// The connection points of `device`, by function and index.
fn device_cps(q: &Q, device: Id<Device>) -> Vec<(CpRef, Cp)> {
    let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    functions.sort_unstable();
    let cps = functions.into_iter().flat_map(|f| {
        let cps = q.get::<FunctionCps>(f);
        cps.iter()
            .map(|c| (CpRef::new(f, c.idx), c.clone()))
            .collect::<Vec<_>>()
    });
    cps.collect()
}

/// A return of which nothing says whose it is: its source has more than one, and outputs of different voltages.
struct Unpaired;

/// The voltage of the circuit a return of `device` closes, by the outputs beside it: the highest of those that are no
/// return, since the return is sized for the most it carries. One of the other current than `current` is of another
/// circuit; where the return says neither and the outputs are of both, they say nothing. Where they differ and the device
/// has a second return for them (two windings of a transformer), each could be the return of either: [`Unpaired`]. On DC
/// the highest counts there too, since the wire is the same.
fn circuit_voltage(
    q: &Q,
    device: Id<Device>,
    current: Option<&AcDc>,
) -> Result<Option<OutputVoltage>, Unpaired> {
    let (returns, outputs): (Vec<_>, Vec<_>) = (device_cps(q, device).into_iter())
        .filter(|(_, c)| c.source_output)
        .partition(|(_, c)| output_returns(c));
    let given: Vec<OutputVoltage> = (outputs.into_iter())
        .filter_map(|(cp, _)| output_at(q, cp))
        .filter(|o| !currents_differ(o.ac_dc.as_ref(), current))
        .collect();
    let says = |current: AcDc| given.iter().any(|o| o.ac_dc.as_ref() == Some(&current));
    if says(AcDc::Ac) && says(AcDc::Dc) {
        return Ok(None);
    }
    let dc = current == Some(&AcDc::Dc) || says(AcDc::Dc);
    let differ = given.iter().any(|o| o.voltage != given[0].voltage);
    let shared = (returns.iter()).filter(|(_, c)| said_current(c) != Some(AcDc::Dc));
    if !dc && differ && shared.count() > 1 {
        return Err(Unpaired);
    }
    // The first of the highest, so that the pin named does not follow from the last read.
    Ok(given.into_iter().rev().max_by_key(|o| o.voltage))
}

/// The highest voltage the name of a pin of `device` that carries L+ states, with the pin.
fn named_plus(q: &Q, device: Id<Device>) -> Option<(Stated, CpRef)> {
    let pins = device_cps(q, device).into_iter().rev();
    pins.filter(|(_, c)| c.potential_role == Some(PotentialType::LPlus))
        .filter_map(|(cp, c)| Some((stated_voltage(&c.designation)?, cp)))
        .max_by_key(|((voltage, _), _)| *voltage)
}

/// One thing that feeds a potential at its own point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feed {
    /// An infeed: a supply mark, an interruption point with an origin.
    Mark(Id<Function>),
    /// The output pin of a source (a power supply, a transformer).
    Output(CpRef),
}

/// What feeds a potential (doc 08 §14.4 rule 7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FedFrom {
    /// Every infeed and every output on it, in the order of the drawing; at least one.
    Feeds(Vec<Feed>),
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
    let part = potential_part(q, p);
    let marks = supply_marks(q, p).into_iter().map(Feed::Mark);
    let outputs = part.get(p).map(|p| source_outputs(q, p)).unwrap_or_default();
    let mut feeds: Vec<Feed> = marks.chain(outputs.into_iter().map(Feed::Output)).collect();
    feeds.sort_by_cached_key(|feed| match feed {
        Feed::Mark(f) => (first_drawn_at(q, *f), String::new(), CpRef::new(*f, 0)),
        Feed::Output(cp) => (first_drawn_at(q, cp.function), cp_text(q, *cp), *cp),
    });
    (!feeds.is_empty()).then_some(FedFrom::Feeds(feeds))
}

/// The infeeds of the potential `p`: its interruption points with an origin, in the order of the drawing.
pub fn supply_marks(q: &Q, p: PotentialId) -> Vec<Id<Function>> {
    let part = potential_part(q, p);
    let ips = part.get(p).map(|p| p.ips.as_slice()).unwrap_or_default();
    let mut marks: Vec<Id<Function>> = ips.iter().copied().filter(|f| is_supply_mark(q, *f)).collect();
    if marks.len() > 1 {
        marks.sort_by_cached_key(|f| (first_drawn_at(q, *f), *f));
    }
    marks
}

/// Whether `f` is an infeed: an interruption point with an origin.
pub fn is_supply_mark(q: &Q, f: Id<Function>) -> bool {
    let f = q.functions().get(f);
    f.is_some_and(|f| matches!(&f.kind, FunctionKind::Ip(ip) if ip.external.is_some()))
}

/// Where the supply mark `f` says it comes from, as it prints ("+Supply / -X0"); empty where it names nothing.
pub fn supply_origin(q: &Q, f: Id<Function>) -> String {
    let external = q.functions().get(f).and_then(|f| match &f.kind {
        FunctionKind::Ip(ip) => ip.external,
        _ => None,
    });
    external.map_or_else(String::new, |x| crate::xref::external_text(q, x))
}

/// The output pins of sources on the potential `p`, in CP order.
pub(crate) fn source_outputs(q: &Q, p: &Potential) -> Vec<CpRef> {
    let is_output = |cp: &&CpRef| {
        let links = q.get::<FunctionLinksOf>(cp.function);
        links.source_outputs.contains(&cp.idx)
    };
    p.cps.iter().filter(is_output).copied().collect()
}

/// The device that supplies what is wired to the source output `cp`: a power supply, a battery, a transformer. `None` for an
/// output of a PLC card, whose current is that of the supply it switches.
pub(crate) fn supply_device(q: &Q, cp: CpRef) -> Option<Id<Device>> {
    let device = q.functions().get(cp.function)?.device?;
    let plc = crate::part_text::main_part(q, device).is_some_and(|c| c.item.sections.plc.is_some());
    let card = plc || q.get::<ChannelsByCp>(()).is_bound(cp.function, cp.idx);
    (!card).then_some(device)
}

/// Whether `device` is a supply of its own wires ([`supply_device`]).
pub fn is_supply_device(q: &Q, device: Id<Device>) -> bool {
    (device_cps(q, device).into_iter()).any(|(cp, c)| c.source_output && supply_device(q, cp).is_some())
}

/// The pins of the function `f` that a supply can come in at: no output, no earth and none that is not physical.
fn input_points(q: &Q, f: Id<Function>) -> Vec<u16> {
    let links = q.get::<FunctionLinksOf>(f);
    let cps = q.get::<FunctionCps>(f);
    let earth = |c: &Cp| c.potential_role.as_ref().is_some_and(is_earth);
    (cps.iter())
        .filter(|c| c.physical && !earth(c) && !links.source_outputs.contains(&c.idx))
        .map(|c| c.idx)
        .collect()
}

/// The functions of a source that its input can stand at: those without a contact (its "DC OK" contact is no input).
fn source_functions(q: &Q, device: Id<Device>) -> Vec<Id<Function>> {
    let without_contact = |f: &Id<Function>| {
        let links = q.get::<FunctionLinksOf>(*f);
        links.passes.is_empty() && !links.terminal_contact
    };
    let functions = q.idx().functions_of_device(device);
    functions.filter(without_contact).collect()
}

/// The outputs of each device that supplies its own wires and has no input (a battery), in the order of the drawing.
pub(crate) fn own_supplies(q: &Q) -> Vec<Vec<CpRef>> {
    let part = q.get::<PotentialPartition>(());
    let mut found: BTreeMap<Id<Device>, Vec<CpRef>> = BTreeMap::new();
    for (f, links) in part.functions() {
        for idx in &links.source_outputs {
            let cp = CpRef::new(f, *idx);
            if let Some(d) = supply_device(q, cp) {
                found.entry(d).or_default().push(cp);
            }
        }
    }
    found.retain(|d, _| (source_functions(q, *d).into_iter()).all(|f| input_points(q, f).is_empty()));
    let mut found: Vec<Vec<CpRef>> = found.into_values().collect();
    found.sort_by_cached_key(|cps| cps.iter().map(|cp| (first_drawn_at(q, cp.function), *cp)).min());
    found
}

/// Where a function is drawn first, in the order of the drawing: the page's position, the row and the column, then the
/// point on the page; the greatest numbers where it is not drawn.
pub fn first_drawn_at(q: &Q, f: Id<Function>) -> (usize, u32, u32, i64, i64) {
    let order = q.get::<DrawnPageOrder>(());
    let places = q.idx().reps_of_function(f).filter_map(|r| {
        let rep = q.reps().get(r)?;
        let page = order.position(PageRef::Drawn(rep.page)).unwrap_or(usize::MAX);
        let cell = q.get::<RepAnchorCell>(r);
        let (row, column) = (cell.as_ref().as_ref()).map_or((u32::MAX, u32::MAX), |c| (c.row, c.column));
        Some((page, row, column, rep.pos.y.0, rep.pos.x.0))
    });
    places
        .min()
        .unwrap_or((usize::MAX, u32::MAX, u32::MAX, i64::MAX, i64::MAX))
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
/// contact (its "DC OK" contact is no input); a source without an input (a battery) is a supply of its own. An output of
/// a PLC card makes no source of it: what waits for a supply there is said of the breakers and supplies. Policy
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
        let Some(d) = q.functions().get(f).and_then(|x| x.device) else {
            continue;
        };
        let source = (links.source_outputs.iter()).any(|idx| supply_device(q, CpRef::new(f, *idx)).is_some());
        if !links.protection && !source {
            continue;
        }
        let of = judged.entry(d).or_default();
        of.functions.insert(f);
        of.source |= source;
        of.protects |= links.protection;
    }
    let mut out: Vec<(Place, UnfedDevice)> = Vec::new();
    for (device, mut of) in judged {
        if of.source {
            of.functions.extend(source_functions(q, device));
        }
        let mut wired = false;
        let mut fed = false;
        let mut takes_input = false;
        let mut inputs: Vec<PotentialId> = Vec::new();
        for f in &of.functions {
            wired |= (q.get::<FunctionCps>(*f).iter()).any(|cp| has_wire(q, *f, cp.idx));
            for idx in input_points(q, *f) {
                takes_input = true;
                let Some(p) = part.potential_at(EndpointKey::Cp(*f, idx)) else {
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
    let (page, row, column, ..) = (functions.iter().map(|f| first_drawn_at(q, *f)).min()).unwrap_or((
        usize::MAX,
        u32::MAX,
        u32::MAX,
        0,
        0,
    ));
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

    /// Doc 08 §14.6 rule 7, the one table of what a name says: the voltage a pin so named states, and the conductor a
    /// potential so named is. Then the table read back (R15): each name the program makes is read as the type and the
    /// voltage it was made of, with a tail too.
    #[test]
    fn what_a_name_says_of_a_pin_and_of_a_conductor() {
        use PotentialType::{Fe, L, L1, L2, L3, LMinus, LPlus, M, N, Pe, Pen, Signal, Undefined};
        let v = |n: i64| Dec3(n * 1000);
        let pin = |n: i64| Some((v(n), None));
        let pin_dc = |n: i64| Some((v(n), Some(AcDc::Dc)));
        let pin_ac = |n: i64| Some((v(n), Some(AcDc::Ac)));
        let of = |ptype: PotentialType| Some((ptype, None));
        let dc = |n: i64| Some((LPlus, Some((v(n), AcDc::Dc))));
        let ac = |n: i64| Some((L, Some((v(n), AcDc::Ac))));
        for (name, as_pin, as_conductor) in [
            ("L1", None, of(L1)),
            ("l1-ext", None, of(L1)),
            ("N", None, of(N)),
            ("L-1", None, of(L)),
            ("L-EXT", None, of(L)),
            ("L+", None, of(LPlus)),
            ("L-", None, of(LMinus)),
            ("L\u{2212}", None, of(LMinus)),
            ("L--2", None, of(LMinus)),
            ("M", None, of(M)),
            ("0V", None, of(M)),
            ("0VDC", None, of(M)),
            ("0VDC-6", None, of(M)),
            ("0V-2", None, of(M)),
            ("0 V", None, of(M)),
            ("0V1", None, of(M)),
            ("0VAC", None, None),
            ("24V", pin(24), dc(24)),
            ("24VDC", pin_dc(24), dc(24)),
            ("+24V", pin_dc(24), dc(24)),
            ("24 V", pin(24), dc(24)),
            ("24 V DC", pin_dc(24), dc(24)),
            ("24V1", pin(24), dc(24)),
            ("+24V2", pin_dc(24), dc(24)),
            ("+12V", pin_dc(12), dc(12)),
            (
                "3,3V",
                Some((Dec3(3300), None)),
                Some((LPlus, Some((Dec3(3300), AcDc::Dc)))),
            ),
            ("230VAC", pin_ac(230), ac(230)),
            // A V alone is direct current up to 60 V and a phase above it; a sign, AC and DC still say which.
            ("60V", pin(60), dc(60)),
            ("61V", pin(61), ac(61)),
            ("110V", pin(110), ac(110)),
            ("230V", pin(230), ac(230)),
            ("400V-2", pin(400), ac(400)),
            ("+230V", pin_dc(230), dc(230)),
            ("230 V DC", pin_dc(230), dc(230)),
            ("24VAC", pin_ac(24), ac(24)),
            // A pin states a voltage here, and no type of a conductor fits.
            ("24V'", pin(24), None),
            ("24V~", pin(24), None),
            ("-24V", pin_dc(24), None),
            ("-12 V", pin_dc(12), None),
            ("24V/102S2:14", pin(24), None),
            ("PE", None, of(Pe)),
            ("PE-1", None, of(Pe)),
            ("PE-1.1", None, of(Pe)),
            ("PE-2", None, of(Pe)),
            ("PE-0VDC", None, None),
            ("PE-N", None, None),
            ("PEN", None, of(Pen)),
            ("FE", None, of(Fe)),
            ("FE-2", None, of(Fe)),
            ("+", None, None),
            ("-", None, None),
            ("+1", None, None),
            ("1L1", None, None),
            ("1L+", None, None),
            ("1M", None, None),
            ("STO1", None, None),
            ("M1", None, None),
            ("V", None, None),
            ("V1", None, None),
            ("24", None, None),
            ("24X", None, None),
            ("24VA", None, None),
            ("L1.2", None, None),
            ("1", None, None),
            ("Feed", None, None),
            ("", None, None),
        ] {
            assert_eq!(stated_voltage(name), as_pin, "{name} as a pin");
            assert_eq!(conductor_of_name(name), as_conductor, "{name} as a conductor");
        }
        for (ptype, voltage, made, states) in [
            (LPlus, Some(v(24)), "24V", Some((v(24), AcDc::Dc))),
            (LPlus, Some(Dec3(3300)), "3.3V", Some((Dec3(3300), AcDc::Dc))),
            (LPlus, Some(v(48)), "48V", Some((v(48), AcDc::Dc))),
            (LPlus, Some(v(60)), "60V", Some((v(60), AcDc::Dc))),
            (LPlus, Some(v(61)), "61VDC", Some((v(61), AcDc::Dc))),
            (LPlus, Some(v(110)), "110VDC", Some((v(110), AcDc::Dc))),
            (LPlus, Some(v(230)), "230VDC", Some((v(230), AcDc::Dc))),
            (LPlus, None, "L+", None),
            (L, Some(v(24)), "24VAC", Some((v(24), AcDc::Ac))),
            (L, Some(v(60)), "60VAC", Some((v(60), AcDc::Ac))),
            (L, Some(v(110)), "110VAC", Some((v(110), AcDc::Ac))),
            (L, Some(v(230)), "230VAC", Some((v(230), AcDc::Ac))),
            (L, None, "L", None),
            (M, Some(v(24)), "0V", None),
            (M, None, "0V", None),
            (LMinus, Some(v(24)), "L-", None),
            (L1, Some(v(400)), "L1", None),
            (L2, None, "L2", None),
            (L3, None, "L3", None),
            (N, Some(v(230)), "N", None),
            (Pe, None, "PE", None),
            (Pen, None, "PEN", None),
            (Fe, None, "FE", None),
        ] {
            assert_eq!(name_of_conductor(&ptype, voltage).as_deref(), Some(made));
            for tail in ["", "-2"] {
                let read = conductor_of_name(&format!("{made}{tail}"));
                assert_eq!(read, Some((ptype.clone(), states.clone())), "{made}{tail}");
            }
        }
        assert_eq!(name_of_conductor(&Signal, Some(v(24))), None);
        assert_eq!(name_of_conductor(&Undefined, None), None);
    }
}
