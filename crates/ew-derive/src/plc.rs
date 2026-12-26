// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC queries of doc 10 §2.10 and §3.1–§3.4: module order and starts per configuration
//! project, then addresses, states, targets and texts per module, and the PLC rows of a station.
//!
//! # Address derivation (doc 10 §3.1)
//!
//! [`ModuleOrder`] lists the modules of a configuration project: stations by (`order`, ID); a station's
//! modules are the station device itself and its descendants that carry a `plc_module` aspect, rack slots
//! first by (rack, slot, subslot), then positional modules in manifold order (a depth-first walk with the
//! children in (`Device.position`, ID) order), whose slot is their 1-based rank. Tags, folios and page
//! order are not inputs, so renumbering never re-addresses (FR-PLC-055).
//!
//! [`ModuleStarts`] is algorithm A1: every manual range is occupied first; then one cursor per direction
//! and address class walks the modules in order, an automatic range takes the first free range of its area
//! at or after the cursor, and the cursor advances by the module's own width whatever its start mode. The
//! widths come from the part's `plc` section (the part use named by `PlcModule.part_use`, else the first
//! part use whose part has one). [`ChannelAddresses`] is A2: `start + bit_of(number)`, rendered by the
//! configuration project's profile (`ew-plcaddr`).
//!
//! # States, targets, texts (doc 10 §3.2–§3.5)
//!
//! [`ChannelStates`] applies A3: an explicit state, a `Tbd` address, the state of the bound target device, a
//! channel that the solenoid-position map claims gives `Reserved` (step 4), else the part's
//! `unbound` state (spare by default). [`SolenoidPositions`] applies the part's position map
//! (`PlcSection.positions`) to the module's valve children (doc 10 §3.2).
//! [`ChannelTargets`] takes the manual target, else
//! the function of the bound CP (direct targets, MVP; traced targets are 1.0). [`ChannelTexts`] determines
//! the designation (manual, else the part pattern over `{n}`), the symbol (manual only: templates are 1.0),
//! the function text (the target device's function text, else the process tag of the device it drives
//! through `DeviceLink{Drives}`) and the process tag (the target device's own, else the driven device's).
//!
//! # Granularity
//!
//! The finest key is a module, station or configuration project (ARCH §6.3). A module reads its channels
//! through the channels-by-module index (`module_channel_ids(module)`, keyed on (module, number) as N1 keys
//! them) and then each channel row by ID, so a channel edit invalidates its module only; step 4 reads
//! the CP → channel index. Stations and device links are found by whole-table reads, cut off early by value.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::Ident;
use ew_plcaddr::{
    AddressProfile, Area, AreaIntervals, MapExpr, MapVar, ProfileError, ProfileFields, Purpose, Size,
};
use ew_schema::{
    AddrSpec, Channel, ChannelKind, ChannelState, Device, DeviceLink, DeviceLinkKind, DeviceState, Endpoint,
    FnDef, Function, IoClass, IoDir, LibCopy, LibDocument, MapSpec, Part, PinMap, PlcArea, PlcConfigProject,
    PlcProfileDef, PlcSection, PlcSize, RepType, Representation, SlotPath, SolenoidChannel,
};

use crate::Q;
use crate::channel_index::{ChannelsByCp, ModuleChannelIds};
use crate::pattern::{PatternError, expand_pattern};
use crate::query::{Policy, Query};

// ---------------------------------------------------------------------------------------------------------
// Shared helpers

/// The part use of a module device that supplies its PLC section, as it prints ([`crate::printed_part`]), with the
/// section; a valve terminal reads it at its count of positions ([`crate::scale_to_count`]: its own in a range, else
/// its part's Positions, from the count the section is written for), so that its channels, its I/O width and its
/// solenoid positions follow the count for every reader.
pub fn module_part(q: &Q, module: Id<Device>) -> Option<(Arc<LibCopy<Part>>, PlcSection)> {
    let dev = q.devices().get(module)?;
    let named = dev.aspects.plc_module.as_ref().and_then(|m| m.part_use);
    let with_plc = |i: usize| {
        let copy = crate::printed_part(q, &dev.parts.get(i)?.part)?;
        let plc = copy.item.sections.plc.clone()?;
        Some((copy, plc))
    };
    let (copy, mut plc) = match named {
        Some(i) => with_plc(usize::from(i)),
        None => (0..dev.parts.len()).find_map(with_plc),
    }?;
    if let Some(count) = crate::valve_count(q, module) {
        crate::scale_to_count(&mut plc, &count);
    }
    Some((copy, plc))
}

/// Whether `device` carries `plc_module` while nothing of it describes a PLC module (a bus node
/// whose part has no PLC data, attached to a CPU, sat in its rack with channels no part gives): it has parts, no
/// imported order number (`type_ident`), and its PLC part is none, or a station's part on a device that is no station
/// (a copy of a station that kept the station's own module).
pub fn not_a_module(q: &Q, device: Id<Device>) -> bool {
    let Some(d) = q.devices().get(device) else {
        return false;
    };
    let Some(m) = d.aspects.plc_module.as_ref() else {
        return false;
    };
    if m.type_ident.is_some() || d.parts.is_empty() {
        return false;
    }
    match module_part(q, device) {
        None => true,
        Some((_, s)) => s.role == ew_schema::PlcRole::Station && d.aspects.plc_station.is_none(),
    }
}

/// The station of a device: the device itself when it carries `plc_station`, else its nearest ancestor that
/// does. A hostile parent cycle terminates: the walk stops at a device it has visited. It reads the rows of the
/// device and its ancestors only, never the whole device table, so an edit of another device does not invalidate
/// its readers.
pub fn station_of(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    let devices = q.devices();
    let mut seen = std::collections::BTreeSet::new();
    let mut at = device;
    while seen.insert(at) {
        let dev = devices.get(at)?;
        if dev.aspects.plc_station.is_some() {
            return Some(at);
        }
        at = dev.parent?;
    }
    None
}

/// The built-in address profiles' files: `content/plc-profiles`, library documents of kind
/// `plc_profile`, compiled in and parsed once ([`builtin_profiles`]).
const BUILTIN_PROFILE_FILES: [&str; 3] = [
    include_str!("../../../content/plc-profiles/siemens-tia-intl.json"),
    include_str!("../../../content/plc-profiles/iec-61131-3.json"),
    include_str!("../../../content/plc-profiles/rockwell-logix.json"),
];

/// The address profile of a profile document: the one parse path of the built-ins and of a user's file.
///
/// # Errors
///
/// The [`ProfileError`] of a profile the engine does not render.
pub fn address_profile(def: &PlcProfileDef) -> Result<AddressProfile, ProfileError> {
    let (a, s) = (&def.mnemonics.area, &def.mnemonics.size);
    AddressProfile::new(ProfileFields {
        id: def.profile.id.clone(),
        version: def.profile.version.clone(),
        label: def.label.clone(),
        absolute: def.absolute,
        base: def.base,
        unit_bits: def.unit_bits,
        word_align: def.word_align,
        area_mnemonics: [&a.i, &a.q, &a.m, &a.pi, &a.pq].map(String::clone),
        size_mnemonics: [&s.bit, &s.byte, &s.word, &s.dword, &s.lword].map(String::clone),
        render_bit: def.render.bit.clone(),
        render_unit: def.render.unit.clone(),
        drawing_prefix: def.render.drawing.clone(),
        exchange_prefix: def.render.exchange.clone(),
        default_start_digital: def.allocation.start.digital,
        default_start_analog: def.allocation.start.analog,
        allocation_verified: def.allocation.verified,
    })
}

/// Why a profile document is no address profile at hand (T2), as a library's listing and `library.embed`
/// say it: `the address profile <id@version> cannot be read: <reason>`; `None` for a profile that renders.
pub fn unreadable_profile(def: &PlcProfileDef) -> Option<ew_l10n::Text> {
    address_profile(def).err().map(|reason| {
        let profile = format!("{}@{}", def.profile.id, def.profile.version);
        text!("lib-profile-unreadable", profile, reason.to_string())
    })
}

/// The built-in address profiles in shipping order (`siemens-tia-intl@2027.1`, `iec-61131-3@2027.1`,
/// `rockwell-logix@2027.1`), parsed once
/// from their compiled-in files. A built-in file that does not read is a build defect, which a test of this crate
/// rules out.
pub fn builtin_profiles() -> &'static [Arc<AddressProfile>] {
    static ALL: std::sync::OnceLock<Vec<Arc<AddressProfile>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        BUILTIN_PROFILE_FILES
            .iter()
            .map(|text| match LibDocument::from_json(text) {
                Ok(LibDocument::PlcProfile(c)) => Arc::new(
                    address_profile(&c.item).unwrap_or_else(|e| panic!("a built-in address profile: {e}")),
                ),
                other => panic!("a built-in address profile file does not read: {other:?}"),
            })
            .collect()
    })
}

/// The address profiles at hand: the built-ins, then the profiles of the project's `plc_profile`
/// `copies` that render and whose pin no built-in has, in copy order. A copy that does not render is left out. A
/// copy that has a built-in's pin takes the built-in's place: the project's own copy comes first, as in
/// [`profile_of`], so a project prints and parses in one notation.
pub fn profiles_at_hand<'a>(
    copies: impl IntoIterator<Item = &'a LibCopy<PlcProfileDef>>,
) -> Vec<Arc<AddressProfile>> {
    let mut held: Vec<Arc<AddressProfile>> = Vec::new();
    for c in copies {
        if let Ok(p) = address_profile(&c.item)
            && held.iter().all(|o| o.reference() != p.reference())
        {
            held.push(Arc::new(p));
        }
    }
    let mut out: Vec<Arc<AddressProfile>> = builtin_profiles()
        .iter()
        .map(|b| pinned_profile(&held, &b.reference()).unwrap_or_else(|| b.clone()))
        .collect();
    for p in held {
        if out.iter().all(|o| o.reference() != p.reference()) {
            out.push(p);
        }
    }
    out
}

/// The profile of the pin `reference` (`id@version`) among `at_hand`.
pub fn pinned_profile(at_hand: &[Arc<AddressProfile>], reference: &str) -> Option<Arc<AddressProfile>> {
    at_hand.iter().find(|p| p.reference() == reference).cloned()
}

/// The address profile of a configuration project: its pin among the project's `plc_profile` copies, else among
/// the built-ins.
pub fn profile_of(q: &Q, cfg: Id<PlcConfigProject>) -> Option<Arc<AddressProfile>> {
    let c = q.table::<PlcConfigProject>().get(cfg)?;
    let reference = c.profile.as_str();
    let copies = q.plc_profiles();
    if let Some(p) = copies
        .iter()
        .filter_map(|(_, c)| address_profile(&c.item).ok())
        .find(|p| p.reference() == reference)
    {
        return Some(Arc::new(p));
    }
    pinned_profile(builtin_profiles(), reference)
}

/// The reference (`id@version`) of the address profile that a configuration project created on demand pins
/// (FR-PLC-008's default): the built-in TIA international profile.
pub fn default_profile() -> String {
    builtin_profiles()[0].reference()
}

/// An address text in the notation of the profile `profile` (`id@version`) at hand (`at_hand`), in the stored form
/// of a channel's `Manual` address: `"I4.0"` under the TIA profile is input byte 4, bit 0. The error
/// is the message a refusal shows: an example address of the channel's own area `area` in the profile's notation
/// (`type one such as I0.1`) for a text that does not parse, or that the profile is not one at hand ("not an address
/// profile of this build or of the project").
pub fn parse_plc_address(
    at_hand: &[Arc<AddressProfile>],
    profile: &str,
    area: Area,
    text: &str,
) -> Result<ew_schema::PlcAddress, String> {
    let Some(p) = pinned_profile(at_hand, profile) else {
        return Err(format!(
            "`{profile}` is not an address profile of this build or of the project, so an address text cannot be \
             read; give auto, excluded or tbd"
        ));
    };
    if !p.absolute {
        return Err(tag_based(profile));
    }
    let Some(a) = p.parse(text) else {
        return Err(format!(
            "`{text}` is not an address: type one such as {}",
            address_example(&p, area)
        ));
    };
    Ok(stored(a))
}

/// The example address of `area` in profile `p` that a refusal names (`I0.1` under TIA, `%IX0.1` under IEC): bit 1 of
/// byte 0, rendered for the drawing.
pub fn address_example(p: &AddressProfile, area: Area) -> String {
    p.render(&ew_plcaddr::PlcAddress::bit(area, 0, 1), Purpose::Drawing)
}

/// The example start of `area` in profile `p` that a refusal names (`I10.0` under TIA, `%IX10.0` under IEC): bit 0 of
/// byte 10, as the start prints ([`module_start_text`]).
pub fn start_address_example(p: &AddressProfile, area: Area) -> String {
    p.render(&ew_plcaddr::PlcAddress::bit(area, 10, 0), Purpose::Drawing)
}

/// The area of a channel of kind `kind`: inputs for `di`, `ai` and counters, outputs for every other kind.
pub fn channel_area(kind: &ChannelKind) -> Area {
    dir_of(kind).as_ref().and_then(dir_area).unwrap_or(Area::Q)
}

/// Why a tag-based profile reads no address text (FR-PLC-009).
fn tag_based(profile: &str) -> String {
    format!(
        "profile {profile} renders its addresses from the station and the slot, so none is typed; give auto, \
         excluded or tbd"
    )
}

/// The stored form of a canonical address (a channel's `Manual` address, `plc.freeze`).
pub fn stored(a: ew_plcaddr::PlcAddress) -> ew_schema::PlcAddress {
    let size = match a.size {
        Size::Bit => PlcSize::Bit,
        Size::Byte => PlcSize::Byte,
        Size::Word => PlcSize::Word,
        Size::DWord => PlcSize::DWord,
        Size::LWord => PlcSize::LWord,
    };
    ew_schema::PlcAddress {
        area: plc_area(a.area),
        size,
        byte: a.byte,
        bit: a.bit,
        extra: ew_schema::Extra::new(),
    }
}

/// A module-start text in the notation of the profile `profile` (`id@version`) at hand (`at_hand`), in the stored
/// form of a `Manual` start (`plc.set_start`): the area and the byte, no size and no bit (`"Q10"`,
/// `"Q10.0"` and `"QB10"` under the TIA profile are output byte 10; see [`AddressProfile::parse_start`]); a byte
/// number alone (`"10"`) is that byte in the area `area` of the field it is typed into. The error is the message a
/// refusal shows, naming an example start of `area` in the profile's notation (`type its byte, such as 10, or its
/// address, such as I10.0`).
pub fn parse_plc_start(
    at_hand: &[Arc<AddressProfile>],
    profile: &str,
    area: Area,
    text: &str,
) -> Result<ew_schema::PlcAddress, String> {
    let Some(p) = pinned_profile(at_hand, profile) else {
        return Err(format!(
            "`{profile}` is not an address profile of this build or of the project, so a start text cannot be read; \
             give auto, excluded or tbd"
        ));
    };
    if !p.absolute {
        return Err(tag_based(profile));
    }
    let bare = text.trim();
    let byte_alone = (!bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit()))
        .then(|| bare.parse::<u32>().ok().map(|byte| (area, byte)))
        .flatten();
    let Some((area, byte)) = byte_alone.or_else(|| p.parse_start(text)) else {
        return Err(format!(
            "`{text}` is not a start: type its byte, such as 10, or its address, such as {}",
            start_address_example(&p, area)
        ));
    };
    Ok(ew_schema::PlcAddress {
        area: plc_area(area),
        size: PlcSize::Bit,
        byte,
        bit: None,
        extra: ew_schema::Extra::new(),
    })
}

/// The example start of `area` in profile `p` (`Q0` under TIA, `%QX0` under IEC): the unit template with the bit-size
/// mnemonic and byte 0.
pub fn start_example(p: &AddressProfile, area: Area) -> String {
    p.render(
        &ew_plcaddr::PlcAddress::unit(area, Size::Bit, 0),
        Purpose::Drawing,
    )
}

/// The reference (`id@version`) of the profile among `at_hand` ([`profiles_at_hand`]) that `text` names: its exact
/// reference, or its ID alone (`iec-61131-3`), compared without regard to ASCII case; the first in `at_hand` order.
/// `None` when no profile at hand has that name (`plc.set_profile`).
pub fn address_profile_named(at_hand: &[Arc<AddressProfile>], text: &str) -> Option<String> {
    let text = text.trim();
    at_hand
        .iter()
        .find(|p| p.reference().eq_ignore_ascii_case(text) || p.id.eq_ignore_ascii_case(text))
        .map(|p| p.reference())
}

/// The stored area of a canonical area.
fn plc_area(a: Area) -> PlcArea {
    match a {
        Area::I => PlcArea::I,
        Area::Q => PlcArea::Q,
        Area::M => PlcArea::M,
        Area::Pi => PlcArea::Pi,
        Area::Pq => PlcArea::Pq,
    }
}

fn area_of(a: &PlcArea) -> Option<Area> {
    Some(match a {
        PlcArea::I => Area::I,
        PlcArea::Q => Area::Q,
        PlcArea::M => Area::M,
        PlcArea::Pi => Area::Pi,
        PlcArea::Pq => Area::Pq,
        PlcArea::Unknown(_) => return None,
    })
}

fn size_of(s: &PlcSize) -> Option<Size> {
    Some(match s {
        PlcSize::Bit => Size::Bit,
        PlcSize::Byte => Size::Byte,
        PlcSize::Word => Size::Word,
        PlcSize::DWord => Size::DWord,
        PlcSize::LWord => Size::LWord,
        PlcSize::Unknown(_) => return None,
    })
}

/// The canonical form of a stored address; `None` for an area or a size of a newer format.
pub fn canonical(a: &ew_schema::PlcAddress) -> Option<ew_plcaddr::PlcAddress> {
    Some(ew_plcaddr::PlcAddress {
        area: area_of(&a.area)?,
        size: size_of(&a.size)?,
        byte: a.byte,
        bit: a.bit,
    })
}

/// The direction of a channel kind: outputs for `do` and `ao`, inputs for `di`, `ai` and counters; none for
/// the others (IO-Link ports, supply pins).
fn dir_of(kind: &ChannelKind) -> Option<IoDir> {
    match kind {
        ChannelKind::Do | ChannelKind::Ao => Some(IoDir::Out),
        ChannelKind::Di | ChannelKind::Ai | ChannelKind::Counter => Some(IoDir::In),
        _ => None,
    }
}

fn is_analog(kind: &ChannelKind) -> bool {
    matches!(kind, ChannelKind::Ai | ChannelKind::Ao)
}

/// The area of a direction.
fn dir_area(dir: &IoDir) -> Option<Area> {
    match dir {
        IoDir::In => Some(Area::I),
        IoDir::Out => Some(Area::Q),
        IoDir::Unknown(_) => None,
    }
}

/// The value of a part-data map over the variable `var` at `x` (doc 10 §2.6): an expression in `var`, or the
/// list entry at index `x`. `None` for an unparsable expression, an expression in the other variable, an
/// index outside a list, an overflow or a form of a newer format.
pub fn eval_map(map: &MapSpec, var: MapVar, x: u32) -> Option<u32> {
    match map {
        MapSpec::Expr(s) => {
            let e = MapExpr::parse(s)?;
            if e.var != var {
                return None;
            }
            e.eval(x)
        }
        MapSpec::List(l) => l.get(usize::try_from(x).ok()?).copied(),
        MapSpec::Unknown(_) => None,
    }
}

/// The value of a part-data channel map at `x`; absent: linear (`x`). See [`eval_map`].
fn map_at(map: Option<&MapSpec>, x: u32) -> Option<u32> {
    map.map_or(Some(x), |m| eval_map(m, MapVar::N, x))
}

/// The channel number a solenoid-position map entry assigns at position index `p` (0-based; doc 10 §2.6):
/// a `p` expression or a list indexed by `p`; `None` when it does not resolve or exceeds `u16`. The single
/// evaluation of the map, shared by `solenoid_positions` and normaliser N2 (`ew-commands`).
pub fn solenoid_channel(entry: &SolenoidChannel, p: u32) -> Option<u16> {
    eval_map(&entry.channel, MapVar::P, p).and_then(|c| u16::try_from(c).ok())
}

/// The pin designation a channel → pin map assigns to channel `number` (doc 10 §3.3, normaliser N3): the
/// pattern expanded by [`expand_pattern`] (`"X2:{n+1}"` → `X2:1` for channel 0), or the list entry at
/// `number`. `None` for a pattern that does not expand, an index outside the list, an empty result or a form
/// of a newer format; [`pin_pattern_error`] gives the reason of the first.
pub fn channel_pin(pin_of: &PinMap, number: u16) -> Option<String> {
    let out = match pin_of {
        PinMap::Pattern(pattern) => expand_pattern(pattern, u32::from(number)).ok()?,
        PinMap::List(l) => l.get(usize::from(number))?.as_str().to_owned(),
        PinMap::Unknown(_) => return None,
    };
    (!out.is_empty()).then_some(out)
}

/// Why a channel → pin map gives no pin for channel `number`, when its pattern does not expand (for the notice
/// of normaliser N3); `None` for the other reasons ([`channel_pin`]).
pub fn pin_pattern_error(pin_of: &PinMap, number: u16) -> Option<PatternError> {
    match pin_of {
        PinMap::Pattern(pattern) => expand_pattern(pattern, u32::from(number)).err(),
        _ => None,
    }
}

/// The solenoids a valve part declares: its `fluid.solenoids`, `None` for a part without a fluid
/// section with solenoids. A device's **valve part** is its first part use whose copy gives `Some`.
pub fn valve_solenoids(part: &Part) -> Option<&[Ident]> {
    part.sections
        .fluid
        .as_ref()
        .map(|f| f.solenoids.as_slice())
        .filter(|s| !s.is_empty())
}

/// The coil CP of solenoid `solenoid` in one function: on a FnDef of contact kind `coil`, its first
/// non-physical CP (by index) whose effective designation (the function's override, else the FnDef CP's) is the
/// solenoid's name; `None` on any other FnDef. A physical coil gives none. Shared by [`solenoid_coil`] and
/// normaliser N2, so the derivation and the binding agree.
pub fn coil_cp(
    def: &FnDef,
    overrides: &ew_schema::KeyedList<ew_schema::CpOverride>,
    solenoid: &Ident,
) -> Option<u16> {
    if def.contact_kind != ew_schema::ContactKind::Coil {
        return None;
    }
    def.cps
        .iter()
        .filter(|cp| !cp.physical)
        .find(|cp| {
            let designation = overrides
                .iter()
                .find(|o| o.idx == cp.idx)
                .and_then(|o| o.designation.as_ref())
                .unwrap_or(&cp.designation);
            designation == solenoid
        })
        .map(|cp| cp.idx)
}

/// `solenoid_coil(device, s)` (replacing the interim rule): a valve **declares**
/// solenoid s exactly when s is in `fluid.solenoids` of its valve part ([`valve_solenoids`]); its coil CP is the
/// first [`coil_cp`] among the device's functions in function-ID order. `None` when the device does not declare s
/// or has no internal coil for it. Read by [`SolenoidPositions`] and, through the same rule, normaliser N2.
pub fn solenoid_coil(q: &Q, device: Id<Device>, solenoid: &Ident) -> Option<crate::CpRef> {
    let dev = q.devices().get(device)?;
    let parts = q.parts();
    let declared = dev.parts.iter().find_map(|u| {
        parts
            .get(u.part.copy)
            .and_then(|c| valve_solenoids(&c.item).map(<[Ident]>::to_vec))
    })?;
    if !declared.contains(solenoid) {
        return None;
    }
    let functions = q.functions();
    let fndefs = q.fndefs();
    let mut fns: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    fns.sort();
    fns.into_iter().find_map(|f| {
        let func = functions.get(f)?;
        let def = fndefs.get(func.def)?;
        coil_cp(&def.item, &func.cp_overrides, solenoid).map(|idx| crate::CpRef::new(f, idx))
    })
}

/// The function whose representation draws an internal coil (doc 11 §3.1: the coil is drawn in its valve's
/// symbol): for a function on a FnDef of contact kind `coil` without a representation of its own, the
/// lowest-ID function of its device on a FnDef of contact kind `valve`; `None` otherwise. The PLC rows and the CP
/// link destinations read it, so a channel bound to an internal coil points at its valve.
pub fn coil_host(q: &Q, function: Id<Function>) -> Option<Id<Function>> {
    let functions = q.functions();
    let fndefs = q.fndefs();
    let kind = |f: &Function| fndefs.get(f.def).map(|d| d.item.contact_kind.clone());
    let func = functions.get(function)?;
    if kind(func) != Some(ew_schema::ContactKind::Coil) || q.idx().reps_of_function(function).next().is_some()
    {
        return None;
    }
    let mut fns: Vec<Id<Function>> = q.idx().functions_of_device(func.device?).collect();
    fns.sort();
    fns.into_iter().find(|f| {
        functions
            .get(*f)
            .is_some_and(|x| kind(x) == Some(ew_schema::ContactKind::Valve))
    })
}

// ---------------------------------------------------------------------------------------------------------
// module_order(cfg)

/// The slot of a module (doc 10 §2.3).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Slot {
    /// An authored rack position.
    Rack {
        /// The rack.
        rack: u16,
        /// The slot.
        slot: u16,
        /// The subslot.
        subslot: Option<u16>,
    },
    /// The 1-based rank among the station's positional modules (manifold order); a valve terminal's head, which is
    /// its own module, is 0 and its modules are counted beside it (doc 10 §3.7).
    Positional(u32),
    /// A slot form of a newer format: listed after the others, not ranked, never addressed.
    Unresolved,
}

/// One module of a configuration project in allocation order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OrderedModule {
    /// The station.
    pub station: Id<Device>,
    /// The module device.
    pub module: Id<Device>,
    /// Its slot.
    pub slot: Slot,
}

/// `module_order(cfg)`: the modules of a configuration project in allocation order (see the module
/// documentation).
#[derive(Debug)]
pub struct ModuleOrder;

impl Query for ModuleOrder {
    type Key = Id<PlcConfigProject>;
    type Value = Vec<OrderedModule>;
    const FAMILY: &'static str = "module_order";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<OrderedModule>> {
        let devices = q.devices();
        let mut stations: Vec<(bool, u32, Id<Device>)> = devices
            .iter()
            .filter_map(|(id, d)| {
                let s = d.aspects.plc_station.as_ref()?;
                (s.config_project == *key).then(|| (s.order.is_none(), s.order.unwrap_or(0), id))
            })
            .collect();
        stations.sort();
        let mut out = Vec::new();
        for (_, _, station) in stations {
            out.extend(station_modules(q, station));
        }
        Arc::new(out)
    }
}

/// The devices of a station's tree: the station, then depth first its descendants, the children of a device in the
/// order of `key` (then ID); a device that is a station of its own ends the walk below it (a nested station owns its
/// modules), and a parent cycle is walked once.
pub fn station_tree<K: Ord>(q: &Q, station: Id<Device>, key: impl Fn(Id<Device>) -> K) -> Vec<Id<Device>> {
    let devices = q.devices();
    let mut walk: Vec<Id<Device>> = Vec::new();
    let mut stack = vec![station];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(d) = stack.pop() {
        if !seen.insert(d) {
            continue;
        }
        walk.push(d);
        let mut children: Vec<(K, Id<Device>)> = q
            .idx()
            .device_children(d)
            .filter(|c| {
                devices
                    .get(*c)
                    .is_some_and(|dev| dev.aspects.plc_station.is_none())
            })
            .map(|c| (key(c), c))
            .collect();
        children.sort();
        stack.extend(children.into_iter().rev().map(|(_, c)| c));
    }
    walk
}

/// The slot of module `module` in its station ([`ModuleOrder`]), the one every place numbers it by: the station's
/// view, the lists, Properties and the slot rules; `None` for a device that is no module of a station.
pub fn module_slot(q: &Q, module: Id<Device>) -> Option<Slot> {
    let station = station_of(q, module)?;
    let cfg = q
        .devices()
        .get(station)?
        .aspects
        .plc_station
        .as_ref()?
        .config_project;
    q.get::<ModuleOrder>(cfg)
        .iter()
        .find(|m| m.module == module)
        .map(|m| m.slot)
}

/// The modules of one station: rack slots first, then positional modules in manifold order.
fn station_modules(q: &Q, station: Id<Device>) -> Vec<OrderedModule> {
    let devices = q.devices();
    // Children in (position, ID) order.
    let walk = station_tree(q, station, |c| devices.get(c).and_then(|dev| dev.position));
    let mut racks = Vec::new();
    let mut positional = Vec::new();
    let mut unresolved = Vec::new();
    for d in walk {
        let Some(m) = devices.get(d).and_then(|dev| dev.aspects.plc_module.as_ref()) else {
            continue;
        };
        match &m.slot {
            SlotPath::Rack(r) => racks.push(OrderedModule {
                station,
                module: d,
                slot: Slot::Rack {
                    rack: r.rack,
                    slot: r.slot,
                    subslot: r.subslot,
                },
            }),
            SlotPath::Positional => positional.push(d),
            // A newer slot form does not take a positional rank, so its siblings keep theirs.
            SlotPath::Unknown(_) => unresolved.push(d),
        }
    }
    racks.sort_by_key(|m| (m.slot, m.module));
    // A valve terminal's head is slot 0: its modules are counted beside it, the first is 1 (doc 10 §3.7).
    let head = usize::from(positional.first() == Some(&station) && crate::is_valve_terminal(q, station));
    racks.extend(
        positional
            .into_iter()
            .enumerate()
            .map(|(i, module)| OrderedModule {
                station,
                module,
                slot: Slot::Positional(u32::try_from(i + 1 - head).unwrap_or(u32::MAX)),
            }),
    );
    racks.extend(unresolved.into_iter().map(|module| OrderedModule {
        station,
        module,
        slot: Slot::Unresolved,
    }));
    racks
}

// ---------------------------------------------------------------------------------------------------------
// module_starts(cfg)

/// The start of one direction of a module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    /// The start byte in the direction's area.
    At(u32),
    /// Not addressed.
    Excluded,
    /// An open item ("TBD").
    Tbd,
    /// Not derivable: an address form of a newer format, or no address profile.
    Unresolved,
}

/// The starts of one module, by direction (`None`: the part has no range in that direction).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ModuleStart {
    /// The input start.
    pub input: Option<Start>,
    /// The output start.
    pub output: Option<Start>,
}

/// `module_starts(cfg)`: algorithm A1 of doc 10 §3.1, the start of every module and direction.
#[derive(Debug)]
pub struct ModuleStarts;

impl Query for ModuleStarts {
    type Key = Id<PlcConfigProject>;
    type Value = BTreeMap<Id<Device>, ModuleStart>;
    const FAMILY: &'static str = "module_starts";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<BTreeMap<Id<Device>, ModuleStart>> {
        let order = q.get::<ModuleOrder>(*key);
        let profile = profile_of(q, *key);
        let devices = q.devices();
        let modules: Vec<(Id<Device>, ew_schema::IoStarts, Vec<ew_schema::IoRange>)> = order
            .iter()
            .filter(|m| m.slot != Slot::Unresolved)
            .map(|m| {
                let starts = devices
                    .get(m.module)
                    .and_then(|d| d.aspects.plc_module.as_ref())
                    .map(|p| p.start.clone())
                    .unwrap_or_default();
                let io = module_io(q, m.module);
                (m.module, starts, io)
            })
            .collect();
        let mut out = BTreeMap::new();
        // A module whose slot is of a newer format is not allocated: its ranges are unresolved.
        for m in order.iter().filter(|m| m.slot == Slot::Unresolved) {
            let mut s = ModuleStart::default();
            for r in module_io(q, m.module) {
                set(&mut s, &r.dir, Start::Unresolved);
            }
            out.insert(m.module, s);
        }
        let Some(prof) = profile else {
            for (module, _, io) in &modules {
                let mut s = ModuleStart::default();
                for r in io {
                    set(&mut s, &r.dir, Start::Unresolved);
                }
                out.insert(*module, s);
            }
            return Arc::new(out);
        };
        let spec = |starts: &ew_schema::IoStarts, dir: &IoDir| match dir {
            IoDir::In => starts.input.clone(),
            _ => starts.output.clone(),
        };
        // Pass 1: every manual range is occupied before any automatic range is placed.
        let mut used = AreaIntervals::new();
        for (_, starts, io) in &modules {
            for r in io {
                if let AddrSpec::Manual(a) = spec(starts, &r.dir) {
                    // A manual start in another area than the range's direction is not placed (unresolved).
                    if let (Some(area), Some(dir)) = (area_of(&a.area), dir_area(&r.dir)) {
                        if area == dir {
                            used.insert(area, a.byte, prof.units(r.bits));
                        }
                    }
                }
            }
        }
        // Pass 2: one cursor per direction and class; it advances by each module's own width.
        let mut cursor: BTreeMap<(u8, u8), u32> = BTreeMap::new();
        for (module, starts, io) in &modules {
            let mut s = ModuleStart::default();
            for r in io {
                let Some(area) = dir_area(&r.dir) else {
                    continue;
                };
                let class = match r.class {
                    IoClass::Analog => 1,
                    _ => 0,
                };
                let ckey = (u8::from(matches!(r.dir, IoDir::Out)), class);
                let default = if class == 1 {
                    prof.default_start_analog
                } else {
                    prof.default_start_digital
                };
                let units = prof.units(r.bits);
                let mut at = *cursor.get(&ckey).unwrap_or(&default);
                if r.bits >= 16 && prof.word_align > 1 {
                    at = at.div_ceil(prof.word_align).saturating_mul(prof.word_align);
                }
                let (start, next) = match spec(starts, &r.dir) {
                    AddrSpec::Manual(a) if area_of(&a.area) == Some(area) => {
                        (Start::At(a.byte), at.saturating_add(units))
                    }
                    AddrSpec::Manual(_) => (Start::Unresolved, at.saturating_add(units)),
                    AddrSpec::Excluded => (Start::Excluded, at.saturating_add(units)),
                    AddrSpec::Tbd => (Start::Tbd, at.saturating_add(units)),
                    AddrSpec::Auto => {
                        let free = used.first_free(area, at, units);
                        used.insert(area, free, units);
                        (Start::At(free), free.saturating_add(units))
                    }
                    AddrSpec::Unknown(_) => (Start::Unresolved, at.saturating_add(units)),
                };
                set(&mut s, &r.dir, start);
                cursor.insert(ckey, next);
            }
            out.insert(*module, s);
        }
        Arc::new(out)
    }
}

/// `module_start_of(module)`: one module's entry of [`ModuleStarts`] of its configuration project, `None` for a module
/// outside every configuration project. A projection read as a cut-off point: a start edit of one
/// module re-runs [`ModuleStarts`] and every module's projection, but only the modules whose own start value changed
/// pass the change on, so [`ChannelAddresses`] re-runs for them alone ("only its 8 channels").
#[derive(Debug)]
pub struct ModuleStartOf;

impl Query for ModuleStartOf {
    type Key = Id<Device>;
    type Value = Option<ModuleStart>;
    const FAMILY: &'static str = "module_start_of";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<ModuleStart>> {
        let start = module_cfg(q, *key).and_then(|(_, cfg)| q.get::<ModuleStarts>(cfg).get(key).copied());
        Arc::new(start)
    }
}

/// The start of `module` in direction `input` (else output) as the profile of its configuration project prints an
/// address: bit 0 of its start byte (`I10.0`, `%IX10.0`), `excluded`, `TBD`. `None` for a module without a range in
/// that direction or a start that does not resolve (no profile, a tag-based one).
pub fn module_start_text(q: &Q, module: Id<Device>, input: bool) -> Option<String> {
    let start = (*q.get::<ModuleStartOf>(module))?;
    let (start, area) = if input {
        (start.input?, Area::I)
    } else {
        (start.output?, Area::Q)
    };
    match start {
        Start::At(byte) => {
            let p = profile_of(q, module_cfg(q, module)?.1).filter(|p| p.absolute)?;
            Some(p.render(&ew_plcaddr::PlcAddress::bit(area, byte, 0), Purpose::Drawing))
        }
        Start::Excluded => Some("excluded".to_owned()),
        Start::Tbd => Some("TBD".to_owned()),
        Start::Unresolved => None,
    }
}

fn set(s: &mut ModuleStart, dir: &IoDir, start: Start) {
    match dir {
        IoDir::In => s.input = Some(start),
        IoDir::Out => s.output = Some(start),
        IoDir::Unknown(_) => {}
    }
}

/// The I/O ranges of a module that A1 allocates: the sums of the port windows of an IO-Link master (doc 10 §3.8: the
/// module's I/O width follows its ports' modes, [`port_windows`]), else the ranges of its part's `plc` section.
pub fn module_io(q: &Q, module: Id<Device>) -> Vec<ew_schema::IoRange> {
    let Some(windows) = port_windows(q, module) else {
        return module_part(q, module).map(|(_, s)| s.io).unwrap_or_default();
    };
    let (input, output) = windows.iter().fold((0u32, 0u32), |(i, o), w| {
        (i.saturating_add(w.input_bytes), o.saturating_add(w.output_bytes))
    });
    [(IoDir::In, input), (IoDir::Out, output)]
        .into_iter()
        .filter(|(_, bytes)| *bytes > 0)
        .map(|(dir, bytes)| ew_schema::IoRange {
            dir,
            bits: bytes.saturating_mul(8),
            class: IoClass::Digital,
            extra: ew_schema::Extra::new(),
        })
        .collect()
}

/// The process-data window of one port of an IO-Link master (doc 10 §3.8, FR-BUS-012), in whole bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PortWindow {
    /// The `multi_function` channel.
    pub channel: Id<Channel>,
    /// Its number.
    pub number: u16,
    /// Its mode (`io_link` when the channel sets none).
    pub mode: ew_schema::PortMode,
    /// The input bytes the port occupies: in IO-Link mode the connected device's process data, else the part's
    /// window; one byte for a DI port; none for a DQ or deactivated port.
    pub input_bytes: u32,
    /// The output bytes, likewise (one byte for a DQ port).
    pub output_bytes: u32,
    /// The IO-Link data of the connected device (the target's part's IO-Link port), in IO-Link mode.
    pub device: Option<ew_schema::IoLinkDevice>,
}

/// The IO-Link data of a device: the first port of its parts' bus sections with bus `io_link` and IO-Link data.
pub fn iolink_device(q: &Q, device: Id<Device>) -> Option<ew_schema::IoLinkDevice> {
    let dev = q.devices().get(device)?;
    let parts = q.parts();
    dev.parts.iter().find_map(|u| {
        let copy = parts.get(u.part.copy)?;
        copy.item.sections.bus.as_ref()?.ports.iter().find_map(|p| {
            (p.bus == ew_schema::BusSystem::IoLink)
                .then(|| p.iolink.clone())
                .flatten()
        })
    })
}

/// The port windows of an IO-Link master module, by channel number: `None` for a module whose part has no IO-Link
/// window (`PlcSection.iolink`). Only the `multi_function` channels are ports.
pub fn port_windows(q: &Q, module: Id<Device>) -> Option<Vec<PortWindow>> {
    let (_, plc) = module_part(q, module)?;
    let window = plc.iolink?;
    let targets = q.get::<ChannelTargets>(module);
    let windows = module_channels(q, module)
        .iter()
        .filter(|c| c.kind == ChannelKind::MultiFunction)
        .map(|c| {
            let mode = c.mode.clone().unwrap_or_default();
            let device = (mode == ew_schema::PortMode::IoLink)
                .then(|| targets.iter().find(|t| t.channel == c.id).and_then(|t| t.device))
                .flatten()
                .and_then(|d| iolink_device(q, d));
            let (input_bytes, output_bytes) = match (&mode, &device) {
                (ew_schema::PortMode::IoLink, Some(d)) => (
                    u32::from(d.input_bits).div_ceil(8),
                    u32::from(d.output_bits).div_ceil(8),
                ),
                (ew_schema::PortMode::IoLink, None) => {
                    (u32::from(window.input_bytes), u32::from(window.output_bytes))
                }
                (ew_schema::PortMode::Di, _) => (1, 0),
                (ew_schema::PortMode::Dq, _) => (0, 1),
                _ => (0, 0),
            };
            PortWindow {
                channel: c.id,
                number: c.number,
                mode,
                input_bytes,
                output_bytes,
                device,
            }
        })
        .collect();
    Some(windows)
}

/// The derived address of a port of an IO-Link master (doc 10 §3.8): the first byte of its window after the windows
/// of the ports before it, in the input area when it has input bytes, else in the output area; a DI or DQ port's bit
/// 0 of its byte; a port without a window, or one whose direction has no start, has none.
fn port_address(windows: &[PortWindow], channel: Id<Channel>, r: &Render<'_>) -> ChannelAddr {
    let Some(at) = windows.iter().position(|w| w.channel == channel) else {
        return ChannelAddr::Unresolved;
    };
    let w = &windows[at];
    let before = |out: bool| -> u32 {
        windows[..at]
            .iter()
            .map(|w| if out { w.output_bytes } else { w.input_bytes })
            .fold(0u32, u32::saturating_add)
    };
    let (out, area) = match (w.input_bytes, w.output_bytes) {
        (0, 0) => return ChannelAddr::Excluded,
        (0, _) => (true, Area::Q),
        _ => (false, Area::I),
    };
    let first = r.start.and_then(|s| if out { s.output } else { s.input });
    let Some(Start::At(start)) = first else {
        return match first {
            Some(Start::Excluded) => ChannelAddr::Excluded,
            Some(Start::Tbd) => ChannelAddr::Tbd,
            _ => ChannelAddr::Unresolved,
        };
    };
    let Some(byte) = start.checked_add(before(out)) else {
        return ChannelAddr::Unresolved;
    };
    let a = match w.mode {
        ew_schema::PortMode::Di | ew_schema::PortMode::Dq => ew_plcaddr::PlcAddress::bit(area, byte, 0),
        _ => ew_plcaddr::PlcAddress::unit(area, Size::Byte, byte),
    };
    match (r.profile, r.place) {
        (Some(p), _) if p.absolute => ChannelAddr::At {
            address: a,
            text: p.render(&a, Purpose::Drawing),
        },
        // A tag-based profile prints a DI or DQ port by its bit offset in the module's range, a port with a window by
        // its channel (FR-PLC-009), as every other channel.
        (Some(p), Some((station, slot))) => {
            let bit = matches!(w.mode, ew_schema::PortMode::Di | ew_schema::PortMode::Dq)
                .then(|| before(out).saturating_mul(p.unit_bits));
            let place = ew_plcaddr::TagPlace {
                station,
                slot: *slot,
                channel: u32::from(w.number),
            };
            ChannelAddr::At {
                address: a,
                text: p.render_tag(&place, area, bit, Purpose::Drawing),
            }
        }
        _ => ChannelAddr::Unresolved,
    }
}

/// The address specification A2 reads for a channel: its own, except that a tag-based profile (FR-PLC-009) reads a
/// `manual` address as `auto`. Such a profile prints a channel from its station, its slot and its own place in the
/// module, so a manual address that it inherits (from a profile change or an import; none is typed under it) names
/// no place of its own: the channel prints its derived address, which neither moves nor vanishes when an earlier
/// module's start moves. The stored value stays and counts again under an absolute profile.
fn spec_of<'a>(c: &'a Channel, profile: Option<&AddressProfile>) -> &'a AddrSpec {
    static AUTO: AddrSpec = AddrSpec::Auto;
    match (&c.address, profile) {
        (AddrSpec::Manual(_), Some(p)) if !p.absolute => &AUTO,
        (spec, _) => spec,
    }
}

/// The data type of a channel's PLC tag (doc 10 §2.4): its own, else the struct type of the IO-Link device on a port
/// in IO-Link mode, else its part's (`ChannelSpec.data_type`).
pub fn channel_data_type(q: &Q, module: Id<Device>, channel: &Channel) -> Option<String> {
    if let Some(t) = &channel.data_type {
        return Some(t.as_str().to_owned());
    }
    if channel.kind == ChannelKind::MultiFunction {
        let from_device = port_windows(q, module)
            .and_then(|w| w.into_iter().find(|w| w.channel == channel.id))
            .and_then(|w| w.device)
            .and_then(|d| d.data_type)
            .map(|t| t.as_str().to_owned());
        if from_device.is_some() {
            return from_device;
        }
    }
    module_part(q, module)
        .and_then(|(_, s)| s.spec_of(channel.number)?.1.data_type.clone())
        .map(|t| t.as_str().to_owned())
}

/// The configuration project of a module (through its station).
fn module_cfg(q: &Q, module: Id<Device>) -> Option<(Id<Device>, Id<PlcConfigProject>)> {
    let station = station_of(q, module)?;
    let cfg = q
        .devices()
        .get(station)?
        .aspects
        .plc_station
        .as_ref()?
        .config_project;
    Some((station, cfg))
}

/// The channel records of a module for the numbers of the part's channel spec, in number order: the module's
/// slice of the channels-by-module index ([`ModuleChannelIds`], keyed on (module, number) as N1 keys the
/// channels), then each row by ID. An edit of one channel invalidates its own module's readers only.
fn module_channels(q: &Q, module: Id<Device>) -> Vec<Arc<Channel>> {
    let Some((_, plc)) = module_part(q, module) else {
        return Vec::new();
    };
    let count = plc.channel_count();
    let table = q.table::<Channel>();
    q.get::<ModuleChannelIds>(module)
        .iter()
        .filter(|(number, _)| *number < count)
        .filter_map(|(_, id)| table.get(*id).cloned())
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// channel_addresses(module)

/// The derived address of a channel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ChannelAddr {
    /// An address with its rendering for drawings and reports ("Q0.1").
    At {
        /// The canonical address.
        address: ew_plcaddr::PlcAddress,
        /// The profile's drawing form.
        text: String,
    },
    /// Not addressed (`Excluded`, or a channel kind without a direction).
    Excluded,
    /// An open item ("TBD").
    Tbd,
    /// Not derivable (no profile, no start, a map that does not parse, an address of a newer format).
    Unresolved,
}

/// One channel's address.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChannelAddrEntry {
    /// The channel.
    pub channel: Id<Channel>,
    /// Its number.
    pub number: u16,
    /// Its address.
    pub address: ChannelAddr,
    /// The address A2 derives for it with the specification `auto` (the module's start and the part's map),
    /// whatever its own specification: the value a `Manual` address deviates from (EW-PLC-012 `manual`). `None`
    /// when that does not resolve to an address.
    pub auto: Option<ew_plcaddr::PlcAddress>,
}

/// `channel_addresses(module)`: algorithm A2 of doc 10 §3.1, in channel-number order.
#[derive(Debug)]
pub struct ChannelAddresses;

impl Query for ChannelAddresses {
    type Key = Id<Device>;
    type Value = Vec<ChannelAddrEntry>;
    const FAMILY: &'static str = "channel_addresses";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<ChannelAddrEntry>> {
        let channels = module_channels(q, *key);
        let located = module_cfg(q, *key);
        let profile = located.and_then(|(_, c)| profile_of(q, c));
        // This module's start only, so another module's start edit cuts off before this family
        let start = *q.get::<ModuleStartOf>(*key);
        let bit_of = module_part(q, *key).and_then(|(_, s)| s.bit_of);
        // A tag-based profile renders from the station and the slot (FR-PLC-009); an absolute one needs neither.
        let place = match (&profile, located) {
            (Some(p), Some((station, cfg))) if !p.absolute => tag_station(q, *key, station, cfg),
            _ => None,
        };
        let r = Render {
            profile: profile.as_deref(),
            place: place.as_ref(),
            start,
        };
        let windows = port_windows(q, *key);
        // A port of an IO-Link master takes its window's address (doc 10 §3.8); every other channel A2's.
        let address_of = |c: &Channel, r: &Render<'_>, bit_of: Option<&MapSpec>| match (
            &windows,
            &c.kind,
            spec_of(c, r.profile),
        ) {
            (Some(w), ChannelKind::MultiFunction, AddrSpec::Auto) => port_address(w, c.id, r),
            _ => address_of(c, r, bit_of),
        };
        let out = channels
            .iter()
            .map(|c| {
                let address = address_of(c, &r, bit_of.as_ref());
                let auto = match (&c.address, &address) {
                    (AddrSpec::Auto, ChannelAddr::At { address, .. }) => Some(*address),
                    (AddrSpec::Auto, _) => None,
                    _ => {
                        let derived = Channel {
                            address: AddrSpec::Auto,
                            ..c.as_ref().clone()
                        };
                        match address_of(&derived, &r, bit_of.as_ref()) {
                            ChannelAddr::At { address, .. } => Some(address),
                            _ => None,
                        }
                    }
                };
                ChannelAddrEntry {
                    channel: c.id,
                    number: c.number,
                    address,
                    auto,
                }
            })
            .collect();
        Arc::new(out)
    }
}

// ---------------------------------------------------------------------------------------------------------
// address_index(cfg)

/// One channel address in use in a configuration project ([`AddressIndex`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AddressUse {
    /// The module device.
    pub module: Id<Device>,
    /// The channel.
    pub channel: Id<Channel>,
    /// Its number.
    pub number: u16,
    /// Its derived address.
    pub address: ew_plcaddr::PlcAddress,
    /// The address as the drawing prints it ("Q0.1").
    pub text: String,
    /// Whether the channel's own specification is `Manual`.
    pub manual: bool,
    /// The first bit of the address in its area (the byte times the profile's unit width, plus the bit).
    pub from: u64,
    /// One past the last bit: `from` plus the access size's width, or plus the window's bytes in the address's area
    /// for an IO-Link port's unit address when that is wider ([`port_windows`]).
    pub to: u64,
}

/// The value of [`AddressIndex`]: the addresses in use and the groups among them that overlap.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AddressIndexV {
    /// Every channel of the configuration project that resolves to an address, in (area, first bit, module, number,
    /// channel) order.
    pub uses: Vec<AddressUse>,
    /// The overlap groups: each connected run of [`uses`](Self::uses) in one area whose bit ranges overlap one
    /// another in a chain (`IW0` against `I1.3`), once, as ascending indices into `uses` (so in address order), two
    /// members or more; the groups in the order of their first member. Their total size is at most `uses.len()`, so
    /// N channels on one address make one group of N, never N(N−1)/2 pairs.
    pub groups: Vec<Vec<usize>>,
}

/// `address_index(cfg)` (doc 10 §2.10): the channel addresses of a configuration project as bit intervals per area,
/// sorted, with the overlap groups (EW-PLC-001). The unit width is the configuration project's profile's; without a
/// shipped profile no address resolves and the value is empty.
#[derive(Debug)]
pub struct AddressIndex;

impl Query for AddressIndex {
    type Key = Id<PlcConfigProject>;
    type Value = AddressIndexV;
    const FAMILY: &'static str = "address_index";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<AddressIndexV> {
        let Some(prof) = profile_of(q, *key) else {
            return Arc::new(AddressIndexV::default());
        };
        let unit = u64::from(prof.unit_bits);
        let channels = q.table::<Channel>();
        let mut uses: Vec<AddressUse> = Vec::new();
        for m in q.get::<ModuleOrder>(*key).iter() {
            let windows = port_windows(q, m.module).unwrap_or_default();
            for e in q.get::<ChannelAddresses>(m.module).iter() {
                let ChannelAddr::At { address, text } = &e.address else {
                    continue;
                };
                let from = u64::from(address.byte) * unit + address.bit.map_or(0, u64::from);
                // An IO-Link port's unit address stands for its whole window in that area (doc 10 §3.8).
                let window = windows
                    .iter()
                    .find(|w| w.channel == e.channel && address.bit.is_none())
                    .map_or(0, |w| {
                        let bytes = match address.area {
                            Area::Q | Area::Pq => w.output_bytes,
                            _ => w.input_bytes,
                        };
                        u64::from(bytes) * unit
                    });
                uses.push(AddressUse {
                    module: m.module,
                    channel: e.channel,
                    number: e.number,
                    address: *address,
                    text: text.clone(),
                    manual: channels
                        .get(e.channel)
                        .is_some_and(|c| matches!(c.address, AddrSpec::Manual(_))),
                    from,
                    to: from + u64::from(address.size.bits()).max(window),
                });
            }
        }
        uses.sort_by(|a, b| {
            (a.address.area, a.from, a.module, a.number, a.channel).cmp(&(
                b.address.area,
                b.from,
                b.module,
                b.number,
                b.channel,
            ))
        });
        // One sweep in (area, first bit) order: a use joins the current run when it starts below the run's end in
        // the same area; the runs of two or more are the groups (the components of the interval-overlap graph).
        let mut groups = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        let mut end = 0u64;
        for (i, u) in uses.iter().enumerate() {
            let joins = run
                .last()
                .is_some_and(|&l| uses[l].address.area == u.address.area && u.from < end);
            if joins {
                run.push(i);
                end = end.max(u.to);
            } else {
                if run.len() > 1 {
                    groups.push(std::mem::take(&mut run));
                }
                run.clear();
                run.push(i);
                end = u.to;
            }
        }
        if run.len() > 1 {
            groups.push(run);
        }
        Arc::new(AddressIndexV { uses, groups })
    }
}

/// The derived (`auto`) address of channel `number` of `module` with the module's current start, whatever the
/// channel's own address specification: the value a `Manual` address is compared against (EW-PLC-012 `manual`,
/// `plc.convert_manual_to_auto`). `None` when the channel or the address does not resolve.
pub fn auto_address(q: &Q, module: Id<Device>, channel: Id<Channel>) -> Option<ew_plcaddr::PlcAddress> {
    q.get::<ChannelAddresses>(module)
        .iter()
        .find(|e| e.channel == channel)
        .and_then(|e| e.auto)
}

/// What renders a module's channel addresses: the configuration project's profile, the module's station name and
/// slot under a tag-based profile, and the module's starts.
struct Render<'a> {
    profile: Option<&'a AddressProfile>,
    place: Option<&'a (String, u32)>,
    start: Option<ModuleStart>,
}

/// The station name and the slot a tag-based profile renders a module's addresses from (FR-PLC-009): `Local` for a
/// module of the configuration project's CPU station, else the station's tag as an identifier (`_201U1`); the slot
/// is the rack slot, else the positional rank. `None` for a module whose slot is of a newer format.
fn tag_station(
    q: &Q,
    module: Id<Device>,
    station: Id<Device>,
    cfg: Id<PlcConfigProject>,
) -> Option<(String, u32)> {
    let slot = match q
        .get::<ModuleOrder>(cfg)
        .iter()
        .find(|m| m.module == module)?
        .slot
    {
        Slot::Rack { slot, .. } => u32::from(slot),
        Slot::Positional(n) => n,
        Slot::Unresolved => return None,
    };
    let local = q
        .table::<PlcConfigProject>()
        .get(cfg)
        .is_some_and(|c| c.cpu == Some(station));
    let name = if local {
        "Local".to_owned()
    } else {
        let tag = q.get::<crate::DeviceTag>(station);
        iec_ident(tag.as_ref().as_ref().map_or("", |t| t.product.as_str()))
    };
    Some((name, slot))
}

/// `text` as a strict IEC 61131-3 identifier (doc 10 §3.4, FR-PLC-047): every character outside `[A-Za-z0-9_]`
/// becomes `_`, runs of underscores collapse, leading and trailing underscores go, and a result that starts with a
/// digit takes a leading `_` (`-201U3-Q1:14` gives `_201U3_Q1_14`). Empty for a text without a letter or a digit.
pub fn iec_ident(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    for c in text.chars() {
        let c = if c.is_ascii_alphanumeric() { c } else { '_' };
        if c == '_' && (out.is_empty() || out.ends_with('_')) {
            continue;
        }
        out.push(c);
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// Whether `text` is a strict IEC 61131-3 identifier (EW-PLC-005): letters, digits and single underscores, not
/// ending in an underscore, and not starting with a digit.
pub fn is_iec_ident(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !text.contains("__")
        && !text.ends_with('_')
        && !text.starts_with(|c: char| c.is_ascii_digit())
}

fn address_of(c: &Channel, r: &Render<'_>, bit_of: Option<&MapSpec>) -> ChannelAddr {
    let (profile, start) = (r.profile, r.start);
    let render = |a: ew_plcaddr::PlcAddress| match profile {
        Some(p) if p.absolute => ChannelAddr::At {
            address: a,
            text: p.render(&a, Purpose::Drawing),
        },
        // A tag-based profile prints the bit's offset in the module's range of its direction, or the channel of a
        // unit address; an address before the range, or a module without a slot, prints none.
        Some(p) => {
            let Some((station, slot)) = r.place else {
                return ChannelAddr::Unresolved;
            };
            let first = start.and_then(|s| match a.area {
                Area::I | Area::Pi => s.input,
                _ => s.output,
            });
            let bit = match (a.bit, first) {
                (None, _) => None,
                (Some(b), Some(Start::At(byte))) => match a.byte.checked_sub(byte) {
                    Some(d) => Some(d.saturating_mul(p.unit_bits).saturating_add(u32::from(b))),
                    None => return ChannelAddr::Unresolved,
                },
                (Some(_), _) => return ChannelAddr::Unresolved,
            };
            let place = ew_plcaddr::TagPlace {
                station,
                slot: *slot,
                channel: u32::from(c.number),
            };
            ChannelAddr::At {
                address: a,
                text: p.render_tag(&place, a.area, bit, Purpose::Drawing),
            }
        }
        None => ChannelAddr::Unresolved,
    };
    match spec_of(c, profile) {
        AddrSpec::Excluded => ChannelAddr::Excluded,
        AddrSpec::Tbd => ChannelAddr::Tbd,
        AddrSpec::Unknown(_) => ChannelAddr::Unresolved,
        AddrSpec::Manual(a) => canonical(a).map_or(ChannelAddr::Unresolved, render),
        AddrSpec::Auto => {
            let Some(dir) = dir_of(&c.kind) else {
                return ChannelAddr::Excluded;
            };
            let (Some(prof), Some(area)) = (profile, dir_area(&dir)) else {
                return ChannelAddr::Unresolved;
            };
            let s = start.and_then(|s| match dir {
                IoDir::In => s.input,
                _ => s.output,
            });
            match s {
                Some(Start::At(byte)) => {
                    let Some(offset) = map_at(bit_of, u32::from(c.number)) else {
                        return ChannelAddr::Unresolved;
                    };
                    let a = if is_analog(&c.kind) {
                        byte.checked_add(offset / prof.unit_bits)
                            .map(|b| ew_plcaddr::PlcAddress::unit(area, Size::Word, b))
                    } else {
                        prof.bit_at(area, byte, offset)
                    };
                    // An address beyond the u32 byte range (a hostile start or map) is not derivable.
                    a.map_or(ChannelAddr::Unresolved, render)
                }
                Some(Start::Excluded) => ChannelAddr::Excluded,
                Some(Start::Tbd) => ChannelAddr::Tbd,
                Some(Start::Unresolved) | None => ChannelAddr::Unresolved,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// channel_targets(module)

/// How a channel's target was found (doc 10 §3.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TargetSource {
    /// The manual `Channel.target` (FR-PLC-054).
    Manual,
    /// The function of the bound CP (an internal coil).
    Direct,
    /// Traced from the module pin through the signal (FR-PLC-018).
    Traced,
}

/// One channel's target (doc 10 §3.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChannelTarget {
    /// The channel.
    pub channel: Id<Channel>,
    /// The target function: the manual target, else the function of the bound CP, else the field function the
    /// module pin's signal reaches.
    pub function: Option<Id<Function>>,
    /// The target function's device.
    pub device: Option<Id<Device>>,
    /// The representation that draws the bound CP's function (the coil on 203–206), else the target's; for a pin of
    /// the module without a target, the one that draws that pin ([`crate::cp_rep`]).
    pub rep: Option<Id<Representation>>,
    /// The bound CP (the coil's internal CP), the link destination of the channel's row (doc 10 §5).
    pub cp: Option<crate::CpRef>,
    /// How the target was found; `None` without a target.
    pub source: Option<TargetSource>,
    /// The target's CP: the bound CP of a direct target, the CP the signal reaches of a traced one.
    pub pin: Option<crate::CpRef>,
    /// The terminals a traced signal passes (FR-PLC-018: "-X1031:5"), by their device, in drawn page order.
    pub passed: Vec<crate::CpRef>,
    /// Whether the signal reaches several field functions and the rank chose one (doc 10 §3.5 "ambiguous").
    pub ambiguous: bool,
}

/// The category rank of a field function's contact kind (doc 10 §3.5: coils and actuators before contacts); `None`
/// for a function that is passed, never chosen (terminals, PLC CPs, bus ports).
fn field_rank(kind: &ew_schema::ContactKind) -> Option<u8> {
    use ew_schema::ContactKind as K;
    match kind {
        K::Coil | K::Valve => Some(0),
        K::BlackBox => Some(1),
        K::No | K::Nc | K::Co | K::Pole => Some(2),
        K::Terminal | K::PlcIo | K::BusPort => None,
        _ => Some(3),
    }
}

/// The order of a traced candidate: category rank, drawn page, function, CP index.
type TraceRank = (u8, usize, Id<Function>, u16);

/// The field function that the signal of the module pin `pin` reaches (doc 10 §3.5, A4's traced branch): a walk over
/// the stitch graph's net and signal edges (wires, cores, interruption-point pairs, terminal levels, plug pins, never
/// bridges), whose CPs are the candidates; terminals and interruption points are passed, a CP of a PLC device or one
/// that a channel binds is never chosen, nor a CP of the module itself. The best candidate is the lowest (category
/// rank, drawn page, function ID, CP index). Returns the chosen CP, the terminal CPs passed on the way to it (a
/// shortest path of the walk from the pin to the chosen CP; a terminal on a branch to another candidate is not passed)
/// and whether there were several candidate functions.
fn trace(q: &Q, module: Id<Device>, pin: crate::CpRef) -> Option<(crate::CpRef, Vec<crate::CpRef>, bool)> {
    use crate::stitch::Level;
    let graph = q.get::<crate::StitchGraphQ>(());
    let start = graph.node_of(ew_model::EndpointKey::Cp(pin.function, pin.idx))?;
    let mut adjacent: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for e in graph
        .edges
        .iter()
        .filter(|e| matches!(e.level, Level::Net | Level::Signal))
    {
        adjacent.entry(e.a).or_default().push(e.b);
        adjacent.entry(e.b).or_default().push(e.a);
    }
    // Breadth first, each node with the node it was reached from, so the path to the chosen target is a shortest one.
    let mut parent: BTreeMap<usize, usize> = BTreeMap::from([(start, start)]);
    let mut queue = std::collections::VecDeque::from([start]);
    let mut cps: Vec<(usize, crate::CpRef)> = Vec::new();
    while let Some(n) = queue.pop_front() {
        cps.extend(
            graph.nodes[n]
                .members
                .iter()
                .filter_map(|m| crate::CpRef::of(*m))
                .map(|cp| (n, cp)),
        );
        for m in adjacent.get(&n).into_iter().flatten() {
            if !parent.contains_key(m) {
                parent.insert(*m, n);
                queue.push_back(*m);
            }
        }
    }
    let functions = q.functions();
    let devices = q.devices();
    let bound = q.get::<ChannelsByCp>(());
    let order = q.get::<crate::DrawnPageOrder>(());
    let page_of = |f: Id<Function>| {
        q.idx()
            .reps_of_function(f)
            .filter_map(|r| q.reps().get(r).map(|r| r.page))
            .filter_map(|p| order.position(crate::PageRef::Drawn(p)))
            .min()
            .unwrap_or(usize::MAX)
    };
    let mut candidates: Vec<(TraceRank, crate::CpRef, usize)> = Vec::new();
    let mut passed: Vec<(usize, crate::CpRef, usize)> = Vec::new();
    for (node, cp) in cps {
        let Some(f) = functions.get(cp.function) else {
            continue;
        };
        let Some(kind) = q.fndefs().get(f.def).map(|d| d.item.contact_kind.clone()) else {
            continue;
        };
        if kind == ew_schema::ContactKind::Terminal {
            passed.push((page_of(cp.function), cp, node));
            continue;
        }
        let plc_device = f
            .device
            .and_then(|d| devices.get(d))
            .is_some_and(|d| d.aspects.plc_module.is_some() || d.aspects.plc_station.is_some());
        let own = f.device.is_some_and(|d| d == module);
        if own || plc_device || bound.is_bound(cp.function, cp.idx) || f.device.is_none() {
            continue;
        }
        if let Some(rank) = field_rank(&kind) {
            candidates.push(((rank, page_of(cp.function), cp.function, cp.idx), cp, node));
        }
    }
    candidates.sort();
    let (_, best, at) = *candidates.first()?;
    let several = candidates.iter().any(|(_, c, _)| c.function != best.function);
    // the nodes on the path from the module pin to the chosen target
    let mut path = std::collections::BTreeSet::from([at]);
    let mut n = at;
    while let Some(&p) = parent.get(&n).filter(|p| **p != n) {
        path.insert(p);
        n = p;
    }
    // a terminal is passed when the path crosses it: two of the path's nodes hold its CPs (a terminal that only hangs
    // off a node of the path, on a branch, is not)
    passed.retain(|(_, _, node)| path.contains(node));
    let mut sides: BTreeMap<Id<Function>, std::collections::BTreeSet<usize>> = BTreeMap::new();
    for (_, c, node) in &passed {
        sides.entry(c.function).or_default().insert(*node);
    }
    passed.retain(|(_, c, _)| sides.get(&c.function).is_some_and(|s| s.len() > 1));
    passed.sort();
    // one entry per terminal: its first CP on the path
    let mut terminals = std::collections::BTreeSet::new();
    passed.retain(|(_, c, _)| terminals.insert(c.function));
    Some((best, passed.into_iter().map(|(_, c, _)| c).collect(), several))
}

/// `channel_targets(module)`: the targets of A4 (doc 10 §3.5), in channel-number order: the manual target, else the
/// function of the bound CP when it lies outside the module (an internal coil), else, for a channel bound to a pin of
/// its own module, the field function the pin's signal reaches ([`trace`]). Only a module with such a channel reads
/// the stitch graph.
#[derive(Debug)]
pub struct ChannelTargets;

impl Query for ChannelTargets {
    type Key = Id<Device>;
    type Value = Vec<ChannelTarget>;
    const FAMILY: &'static str = "channel_targets";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<ChannelTarget>> {
        let functions = q.functions();
        let reps = q.reps();
        let drawn = |f: Id<Function>| {
            q.idx()
                .reps_of_function(f)
                .find(|r| reps.get(*r).is_some_and(|r| r.rep_type != RepType::ContactImage))
        };
        let out = module_channels(q, *key)
            .iter()
            .map(|c| {
                let cp = match &c.binding {
                    Some(Endpoint::Cp(f, idx)) if functions.contains(*f) => Some(crate::CpRef::new(*f, *idx)),
                    _ => None,
                };
                let bound = cp.map(|cp| cp.function);
                // A pin of the module itself is no target: the target lies behind the pin, where tracing finds it.
                let on_module =
                    bound.is_some_and(|f| functions.get(f).is_some_and(|f| f.device == Some(*key)));
                let manual = c.target.filter(|f| functions.contains(*f));
                let (function, source, pin, passed, ambiguous) = match (manual, cp) {
                    (Some(f), _) => (Some(f), Some(TargetSource::Manual), None, Vec::new(), false),
                    (None, Some(cp)) if !on_module => (
                        Some(cp.function),
                        Some(TargetSource::Direct),
                        Some(cp),
                        Vec::new(),
                        false,
                    ),
                    (None, Some(cp)) => match trace(q, *key, cp) {
                        Some((hit, passed, several)) => (
                            Some(hit.function),
                            Some(TargetSource::Traced),
                            Some(hit),
                            passed,
                            several,
                        ),
                        None => (None, None, None, Vec::new(), false),
                    },
                    (None, None) => (None, None, None, Vec::new(), false),
                };
                let rep_of = |f: Id<Function>| drawn(f).or_else(|| coil_host(q, f).and_then(drawn));
                ChannelTarget {
                    channel: c.id,
                    function,
                    device: function.and_then(|f| functions.get(f).and_then(|f| f.device)),
                    // An internal coil is drawn in its valve's symbol; the target of a pin of the module, traced or
                    // chosen by hand, by its own symbol; such a pin without a target by the box that draws it (a card's
                    // share, doc 10 §3.6), none where none does.
                    rep: if on_module && function.is_some() {
                        function.and_then(rep_of)
                    } else if on_module {
                        cp.and_then(|cp| crate::cp_rep(q, cp.function, cp.idx))
                    } else {
                        bound.or(function).and_then(rep_of)
                    },
                    cp,
                    source,
                    pin,
                    passed,
                    ambiguous,
                }
            })
            .collect();
        Arc::new(out)
    }
}

// ---------------------------------------------------------------------------------------------------------
// solenoid_positions(module)

/// One solenoid of one valve position of a module (doc 10 §2.6, §3.2 step 4): what the module part's
/// solenoid-position map assigns, and what the valve child at that position declares.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SolenoidSlot {
    /// The 1-based position (`Device.position`; the map's index is `position − 1`).
    pub position: u32,
    /// The solenoid name of the map entry ("14").
    pub solenoid: Ident,
    /// The channel number the map assigns; `None` when the entry does not resolve at this position or the
    /// number is not below the part's channel count.
    pub channel: Option<u16>,
    /// The valve or blanking plate that holds the position ([`crate::ValveSlots`]).
    pub valve: Option<Id<Device>>,
    /// The valve's coil CP for the solenoid ([`solenoid_coil`]); `None` when the valve does not declare the
    /// solenoid or no valve sits at the position.
    pub coil: Option<crate::CpRef>,
}

/// `solenoid_positions(module)`: the solenoid-position map of the module's part (doc 10 §2.6
/// `[plc.positions]`) applied to the module's valve children, one [`SolenoidSlot`] per position (1 …
/// `count`) and map entry, in (position, map order). Empty for a module whose part has no position map.
/// Derivation step 4 of doc 10 §3.2 ([`ChannelStates`]) and, later, EW-PLC-012 read it; normaliser
/// N2 (`ew-commands`) applies the same map through [`solenoid_channel`] and the rule of [`solenoid_coil`].
#[derive(Debug)]
pub struct SolenoidPositions;

impl Query for SolenoidPositions {
    type Key = Id<Device>;
    type Value = Vec<SolenoidSlot>;
    const FAMILY: &'static str = "solenoid_positions";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<SolenoidSlot>> {
        let Some((_, plc)) = module_part(q, *key) else {
            return Arc::new(Vec::new());
        };
        let Some(map) = plc.positions.as_ref() else {
            return Arc::new(Vec::new());
        };
        let channel_count = plc.channel_count();
        let held = q.get::<crate::ValveSlots>(*key);
        let mut out = Vec::new();
        for position in 1..=u32::from(map.count) {
            let valve = match held.slots.get(position as usize - 1) {
                Some(crate::ValveSlot::Valve { device, .. } | crate::ValveSlot::Blank { device }) => {
                    Some(*device)
                }
                _ => None,
            };
            for entry in &map.map {
                let channel = solenoid_channel(entry, position - 1).filter(|c| *c < channel_count);
                let coil = valve.and_then(|v| solenoid_coil(q, v, &entry.solenoid));
                out.push(SolenoidSlot {
                    position,
                    solenoid: entry.solenoid.clone(),
                    channel,
                    valve,
                    coil,
                });
            }
        }
        Arc::new(out)
    }
}

/// The outputs of valve position `position` (1-based) of `module` by solenoid: each solenoid of its part's map with
/// the printed address of its channel (`("14", "Q2.4")`), in map order; a solenoid whose channel has no address is left
/// out. Empty for a module without a solenoid map (a multipin terminal).
pub fn position_outputs(q: &Q, module: Id<Device>, position: u32) -> Vec<(String, String)> {
    let addresses = q.get::<ChannelAddresses>(module);
    q.get::<SolenoidPositions>(module)
        .iter()
        .filter(|s| s.position == position)
        .filter_map(|s| {
            let n = s.channel?;
            let text = addresses
                .iter()
                .find(|e| e.number == n)
                .and_then(|e| match &e.address {
                    ChannelAddr::At { text, .. } => Some(text.clone()),
                    _ => None,
                })?;
            Some((s.solenoid.as_str().to_owned(), text))
        })
        .collect()
}

/// A valve position's outputs in one text, each solenoid with its output (`14 Q2.0 / 12 Q2.1`): the station view's
/// Addresses cell and the preview of a position's change, one form for both.
pub fn outputs_text<S: AsRef<str>>(outputs: &[(S, S)]) -> String {
    outputs
        .iter()
        .map(|(s, a)| format!("{} {}", s.as_ref(), a.as_ref()))
        .collect::<Vec<_>>()
        .join(" / ")
}

// ---------------------------------------------------------------------------------------------------------
// channel_states(module)

/// The effective state of a channel (doc 10 §3.2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EffectiveState {
    /// Bound to a used device.
    Used,
    /// Spare.
    Spare,
    /// Reserved.
    Reserved,
    /// Deactivated.
    Deactivated,
    /// The module or its target device is not fitted.
    NotFitted,
    /// The address is an open item.
    Tbd,
}

impl EffectiveState {
    /// The state as reports print it.
    pub fn name(self) -> &'static str {
        match self {
            EffectiveState::Used => "used",
            EffectiveState::Spare => "spare",
            EffectiveState::Reserved => "reserved",
            EffectiveState::Deactivated => "deactivated",
            EffectiveState::NotFitted => "not fitted",
            EffectiveState::Tbd => "TBD",
        }
    }
}

fn explicit(s: &ChannelState) -> Option<EffectiveState> {
    match s {
        ChannelState::Spare => Some(EffectiveState::Spare),
        ChannelState::Reserved => Some(EffectiveState::Reserved),
        ChannelState::Deactivated => Some(EffectiveState::Deactivated),
        ChannelState::Unknown(_) => None,
    }
}

/// `channel_states(module)`: A3 of doc 10 §3.2 (steps 1 to 5), in channel-number order. Step 4 reads
/// [`SolenoidPositions`].
#[derive(Debug)]
pub struct ChannelStates;

impl Query for ChannelStates {
    type Key = Id<Device>;
    type Value = Vec<(Id<Channel>, EffectiveState)>;
    const FAMILY: &'static str = "channel_states";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<(Id<Channel>, EffectiveState)>> {
        let unbound = module_part(q, *key)
            .and_then(|(_, s)| s.unbound.as_ref().and_then(explicit))
            .unwrap_or(EffectiveState::Spare);
        let targets = q.get::<ChannelTargets>(*key);
        let slots = q.get::<SolenoidPositions>(*key);
        let devices = q.devices();
        let channels = module_channels(q, *key);
        let module_fitted = crate::is_fitted(q, *key);
        // Step 4: the map claims channel c when it assigns c to solenoid s of position p, the valve at p
        // declares s, and s is unbound or bound to c. Only an unbound channel reaches step 4, so "bound to c"
        // cannot hold there; a coil counts as bound when any channel binds it, of this module or another
        // (a valve moved by `assembly.attach` keeps its binding) and whatever its ID: the CP → channel index, as normaliser N2 and `plc.bind_channel` read it. A module
        // whose map claims nothing does not read it.
        let claimed: std::collections::BTreeSet<u16> =
            if module_fitted && slots.iter().any(|s| s.coil.is_some() && s.channel.is_some()) {
                let bound = q.get::<ChannelsByCp>(());
                slots
                    .iter()
                    .filter_map(|s| {
                        let coil = s.coil?;
                        let channel = s.channel?;
                        (!bound.is_bound(coil.function, coil.idx)).then_some(channel)
                    })
                    .collect()
            } else {
                std::collections::BTreeSet::new()
            };
        let out = channels
            .iter()
            .map(|c| {
                let target = targets.iter().find(|t| t.channel == c.id);
                let target_dev = target.and_then(|t| t.device).and_then(|d| devices.get(d));
                let state = if !module_fitted || target_dev.is_some_and(|d| !crate::is_fitted(q, d.id)) {
                    EffectiveState::NotFitted
                } else if let Some(s) = c.state.as_ref().and_then(explicit) {
                    s
                } else if c.address == AddrSpec::Tbd {
                    EffectiveState::Tbd
                } else if let Some(dev) = target_dev {
                    match crate::counted_state(q, dev.id) {
                        DeviceState::NotFitted => EffectiveState::NotFitted,
                        DeviceState::Spare => EffectiveState::Spare,
                        DeviceState::Reserved => EffectiveState::Reserved,
                        _ => EffectiveState::Used,
                    }
                } else if own_pin_wired(q, *key, c) {
                    EffectiveState::Used
                } else if c.binding.is_none() && claimed.contains(&c.number) {
                    EffectiveState::Reserved
                } else {
                    unbound
                };
                (c.id, state)
            })
            .collect();
        Arc::new(out)
    }
}

/// Whether `channel` is bound to a pin of its own module (`module`) and a wire reaches that pin: the channel without a
/// target that counts as used until tracing finds what the wire leads to (doc 10 §3.2 step 3).
pub(crate) fn own_pin_wired(q: &Q, module: Id<Device>, channel: &Channel) -> bool {
    match channel.binding {
        Some(Endpoint::Cp(f, idx)) => {
            q.functions().get(f).is_some_and(|f| f.device == Some(module))
                && q.idx().connections_at_cp(f, idx).next().is_some()
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------------------
// channel_texts(module)

/// The determined texts of a channel (doc 10 §2.4, §3.4).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ChannelText {
    /// The designation: manual, else the part's pattern over `{n}`.
    pub designation: Option<String>,
    /// The symbol: manual, else the configuration project's template over the target ([`symbol_from_template`]).
    pub symbol: Option<String>,
    /// The function text: the target device's, else the process tag of the device it drives.
    pub function_text: Option<ew_mltext::MlText>,
    /// The process tag: the target device's own, else that of the device it drives.
    pub process_tag: Option<String>,
}

/// The tokens of a symbol template (doc 10 §3.4, FR-PLC-017).
const SYMBOL_TOKENS: [&str; 7] = [
    "target.process_tag",
    "target.dt",
    "target.function_text",
    "pin",
    "module.dt",
    "channel.number",
    "address",
];

/// Why `template` is no symbol template (`fields.set` refuses it): an unclosed `{`, a stray `}`, an empty
/// alternative or a token that is not one of doc 10 §3.4's; `None` for a template that expands.
pub fn symbol_template_error(template: &str) -> Option<String> {
    let mut rest = template;
    loop {
        match (rest.find('{'), rest.find('}')) {
            (None, None) => return None,
            (None, Some(_)) => return Some("a `}` closes no `{`".to_owned()),
            (Some(open), close) if close.is_some_and(|c| c < open) => {
                return Some("a `}` closes no `{`".to_owned());
            }
            (Some(open), _) => {
                let Some(len) = rest[open..].find('}') else {
                    return Some("a `{` is not closed".to_owned());
                };
                for token in rest[open + 1..open + len].split('|') {
                    if !SYMBOL_TOKENS.contains(&token) {
                        return Some(format!(
                            "`{{{token}}}` is no token; the tokens are {}",
                            SYMBOL_TOKENS.map(|t| format!("{{{t}}}")).join(", ")
                        ));
                    }
                }
                rest = &rest[open + len + 1..];
            }
        }
    }
}

/// A symbol template expanded over `value` (doc 10 §3.4): each `{a|b}` takes the first of its tokens whose value is
/// not empty; a placeholder whose every token is empty gives no symbol (`{target.process_tag}` on a spare valve), and
/// so does a template that [`symbol_template_error`] refuses. Under `strict_iec` the result is cleaned into an IEC
/// identifier ([`iec_ident`]); an empty result is no symbol.
pub fn symbol_from_template(
    template: &str,
    strict_iec: bool,
    value: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    if symbol_template_error(template).is_some() {
        return None;
    }
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let len = rest[open..].find('}')?;
        let text = rest[open + 1..open + len]
            .split('|')
            .find_map(|t| value(t).filter(|v| !v.is_empty()))?;
        out.push_str(&text);
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    let out = if strict_iec { iec_ident(&out) } else { out };
    (!out.is_empty()).then_some(out)
}

/// The process-tag scheme of the project settings as a matcher (FR-PLC-049): the regular expression `text`, which
/// a whole tag must match; its named groups are the tag's parts (`(?P<area>TA\d\d)-(?P<kind>[A-Z]+)-(?P<number>\d+)`
/// parses TA05-V-15 into area TA05, kind V and number 15). The error says why the text is no regular expression.
///
/// # Errors
///
/// The regular-expression parser's message for a text that does not compile.
pub fn process_tag_scheme(text: &str) -> Result<regex::Regex, String> {
    regex::Regex::new(&format!("^(?:{text})$")).map_err(|e| e.to_string())
}

/// The named parts of `tag` under the scheme (FR-PLC-049), in the scheme's group order; `None` when the tag does not
/// match. A group that matched nothing is left out.
pub fn process_tag_parts(scheme: &regex::Regex, tag: &str) -> Option<Vec<(String, String)>> {
    let caps = scheme.captures(tag)?;
    Some(
        scheme
            .capture_names()
            .flatten()
            .filter_map(|n| caps.name(n).map(|m| (n.to_owned(), m.as_str().to_owned())))
            .collect(),
    )
}

/// A channel kind in English as the PLC lists and the navigator print it (`DO`, `AI`, `multi-function`): the English
/// of [`crate::text::channel_kind`].
pub fn channel_kind_word(k: &ChannelKind) -> String {
    crate::text::channel_kind(k).english()
}

/// The device a device drives (`DeviceLink{Drives}` from it; the smallest link ID when there are several).
pub fn driven_device(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    q.table::<DeviceLink>()
        .iter()
        .find(|(_, l)| l.from == device && l.kind == DeviceLinkKind::Drives)
        .map(|(_, l)| l.to)
}

/// `channel_texts(module)`: the determined texts, in channel-number order.
#[derive(Debug)]
pub struct ChannelTexts;

impl Query for ChannelTexts {
    type Key = Id<Device>;
    type Value = Vec<(Id<Channel>, ChannelText)>;
    const FAMILY: &'static str = "channel_texts";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<(Id<Channel>, ChannelText)>> {
        let part = module_part(q, *key);
        // A channel's pattern is its spec's, over its number in that spec (a card of two kinds counts each from 0).
        let pattern_of = |number: u16| -> Option<(String, u16)> {
            let (first, spec) = part.as_ref()?.1.spec_of(number)?;
            Some((spec.designation.clone()?, number - first))
        };
        let targets = q.get::<ChannelTargets>(*key);
        let devices = q.devices();
        let policy = module_cfg(q, *key).and_then(|(_, cfg)| {
            q.table::<PlcConfigProject>()
                .get(cfg)
                .and_then(|c| c.symbols.clone())
        });
        let product = |d: Id<Device>| {
            q.get::<crate::DeviceTag>(d)
                .as_ref()
                .as_ref()
                .map(|t| t.product.clone())
        };
        // a pattern that does not expand gives no automatic designation
        let out = module_channels(q, *key)
            .iter()
            .map(|c| {
                let designation = c.designation.as_ref().map(|d| d.as_str().to_owned()).or_else(|| {
                    let (pattern, n) = pattern_of(c.number)?;
                    match expand_pattern(&pattern, u32::from(n)) {
                        Ok(text) => (!text.is_empty()).then_some(text),
                        Err(_) => None,
                    }
                });
                let device = targets.iter().find(|t| t.channel == c.id).and_then(|t| t.device);
                let own = device.and_then(|d| devices.get(d));
                // The device the target drives: its `drives` link, else the one its tubes reach (doc 11 §3.3).
                let driven_tag = device
                    .and_then(|d| crate::tracked_target(q, d))
                    .and_then(|d| devices.get(d))
                    .and_then(|d| d.process_tag.as_ref().map(|t| t.as_str().to_owned()));
                let own_tag = own.and_then(|d| d.process_tag.as_ref().map(|t| t.as_str().to_owned()));
                let process_tag = own_tag.or(driven_tag);
                // The target's automatic function text: its own, a mounted sensor's from its actuator (doc 11 §3.4);
                // else what it says of the device it drives.
                let function_text = own
                    .map(|d| crate::auto_function_text(q, d.id))
                    .filter(|t| !t.is_empty())
                    .or_else(|| device.and_then(|d| driven_text(q, d)).map(|(text, _)| text));
                let target = targets.iter().find(|t| t.channel == c.id);
                let symbol = c.symbol.as_ref().map(|s| s.as_str().to_owned()).or_else(|| {
                    let policy = policy.as_ref()?;
                    let template = policy.template.as_ref()?;
                    let value = |token: &str| -> Option<String> {
                        match token {
                            "target.process_tag" => process_tag.clone(),
                            "target.dt" => device.and_then(product),
                            "target.function_text" => function_text
                                .as_ref()
                                .map(|t| crate::printed_text(q, t).to_owned()),
                            "pin" => target.and_then(|t| t.pin).and_then(|pin| {
                                q.get::<crate::FunctionCps>(pin.function)
                                    .iter()
                                    .find(|cp| cp.idx == pin.idx)
                                    .map(|cp| cp.designation.to_string())
                            }),
                            "module.dt" => product(*key),
                            "channel.number" => Some(c.number.to_string()),
                            "address" => q
                                .get::<ChannelAddresses>(*key)
                                .iter()
                                .find(|e| e.channel == c.id)
                                .and_then(|e| match &e.address {
                                    ChannelAddr::At { text, .. } => Some(text.clone()),
                                    _ => None,
                                }),
                            _ => None,
                        }
                    };
                    symbol_from_template(template, policy.strict_iec, &value)
                });
                (
                    c.id,
                    ChannelText {
                        designation,
                        symbol,
                        function_text,
                        process_tag,
                    },
                )
            })
            .collect();
        Arc::new(out)
    }
}

/// The function text a device without one of its own has from the device it drives, and that device (a used valve
/// carries none, doc 10 §3.4): the driven device's process tag, else its function text; `None` where it drives none or
/// that one has neither, or the device has an automatic text of its own ("Spare", doc 11 §8.4 rule 14).
pub fn driven_text(q: &Q, device: Id<Device>) -> Option<(ew_mltext::MlText, Id<Device>)> {
    if !crate::auto_function_text(q, device).is_empty() {
        return None;
    }
    let driven = crate::tracked_target(q, device)?;
    let tag = q.devices().get(driven)?.process_tag.clone();
    let text = tag.map_or_else(
        || crate::auto_function_text(q, driven),
        |t| ew_mltext::MlText::neutral(t.as_str()),
    );
    (!text.is_empty()).then_some((text, driven))
}

// ---------------------------------------------------------------------------------------------------------
// channels_by_target()

/// The value of [`ChannelsByTarget`]: by function, the channels whose manual or traced target it is, and the channels
/// whose traced signal passes it as a terminal; each list in channel-ID order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TargetedChannels {
    /// The channels by their manual or traced target function.
    pub targets: BTreeMap<Id<Function>, Vec<Id<Channel>>>,
    /// The channels by a terminal function their traced signal passes (FR-PLC-018's option).
    pub terminals: BTreeMap<Id<Function>, Vec<Id<Channel>>>,
}

/// `channels_by_target()`: the channels whose target is a manual or traced one (doc 10 §3.5), by target function, and
/// the channels by the terminals their traced signal passes. The direct targets are left out: their function is
/// bound, which [`PlcAddressText`] reads through the CP → channel index. A cut-off point over every station's targets,
/// so a `PlcAddress` slot re-renders only when a manual or traced target changes.
#[derive(Debug)]
pub struct ChannelsByTarget;

impl Query for ChannelsByTarget {
    type Key = ();
    type Value = TargetedChannels;
    const FAMILY: &'static str = "channels_by_target";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<TargetedChannels> {
        let mut out: BTreeMap<Id<Function>, Vec<Id<Channel>>> = BTreeMap::new();
        let mut terminals: BTreeMap<Id<Function>, Vec<Id<Channel>>> = BTreeMap::new();
        let mut cfgs: Vec<Id<PlcConfigProject>> = Vec::new();
        for station in stations(q) {
            let cfg = q
                .devices()
                .get(station)
                .and_then(|d| d.aspects.plc_station.as_ref().map(|s| s.config_project));
            if let Some(cfg) = cfg.filter(|c| !cfgs.contains(c)) {
                cfgs.push(cfg);
            }
        }
        for cfg in cfgs {
            for m in q.get::<ModuleOrder>(cfg).iter() {
                for t in q.get::<ChannelTargets>(m.module).iter() {
                    if let (Some(f), Some(TargetSource::Manual | TargetSource::Traced)) =
                        (t.function, t.source)
                    {
                        out.entry(f).or_default().push(t.channel);
                    }
                    for cp in &t.passed {
                        terminals.entry(cp.function).or_default().push(t.channel);
                    }
                }
            }
        }
        for list in out.values_mut().chain(terminals.values_mut()) {
            list.sort();
            list.dedup();
        }
        Arc::new(TargetedChannels {
            targets: out,
            terminals,
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// plc_address_text(function)

/// The printed PLC addresses of a function (doc 10 §3.6): what a `PlcAddress` text slot
/// of a representation drawing it prints, and what each bound pin of a black-box module prints beside it. Never
/// stored (FR-PLC-007): every text is the derived [`ChannelAddr`] of the bound channel rendered by the
/// configuration project's profile.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PlcAddressTexts {
    /// The slot text: the addresses of the function's own bound CPs, else (a fluid function, contact kind
    /// `valve`) of the bound internal coil CPs of its device's other functions; in solenoid order (a CP designated
    /// `14`, then `12`, then the others by CP index), joined by `" / "`; else the addresses of the channels whose
    /// manual or traced target the function is, in channel-ID order (a relay coil wired to a card output); for a
    /// cylinder sensor's mark, its input's, plugged or wired (doc 11 §3.4 rule 10);
    /// else, with the drawing setting `plc_address_at_terminals`, the addresses of the channels whose traced signal
    /// passes the function as a terminal (FR-PLC-018's option). `None` when no address resolves.
    pub text: Option<String>,
    /// The function's own bound CPs that resolve, by CP index: `(idx, address text)`.
    pub pins: Vec<(u16, String)>,
    /// A valve's address per solenoid, in solenoid order: `(designation, address text)`, the parts of `text` that a
    /// symbol prints at each solenoid (a `plc_address` slot naming its `solenoid`); empty for any other function.
    pub solenoids: Vec<(String, String)>,
}

/// `plc_address_text(function)`: the [`PlcAddressTexts`] of a function. A CP bound to several channels prints the
/// channel with the lowest ID. An address resolves to the profile's drawing form (`Q0.1`), an open item to
/// `TBD`; an excluded or unresolved address prints nothing, and so does a function without a binding.
#[derive(Debug)]
pub struct PlcAddressText;

impl Query for PlcAddressText {
    type Key = Id<Function>;
    type Value = PlcAddressTexts;
    const FAMILY: &'static str = "plc_address_text";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<PlcAddressTexts> {
        let Some(function) = q.functions().get(*key).cloned() else {
            return Arc::new(PlcAddressTexts::default());
        };
        let bound = q.get::<ChannelsByCp>(());
        let channels = q.table::<Channel>();
        let address = |id: Id<Channel>| -> Option<String> {
            let module = channels.get(id)?.module;
            let entry = q.get::<ChannelAddresses>(module);
            crate::text::channel_address(&entry.iter().find(|e| e.channel == id)?.address).map(str::to_owned)
        };
        // (solenoid rank, function, CP index, designation, text) of the bound CPs of `f` that `keep` admits
        type Bound = (u8, Id<Function>, u16, String, String);
        let collect = |f: Id<Function>, keep: &dyn Fn(&crate::Cp) -> bool| -> Vec<Bound> {
            q.get::<crate::FunctionCps>(f)
                .iter()
                .filter(|cp| keep(cp))
                .filter_map(|cp| {
                    let channel = bound.at_cp(f, cp.idx).next()?;
                    let rank = match cp.designation.as_str() {
                        "14" => 0,
                        "12" => 1,
                        _ => 2,
                    };
                    Some((rank, f, cp.idx, cp.designation.clone(), address(channel)?))
                })
                .collect()
        };
        let mut own = collect(*key, &|_| true);
        let pins = {
            let mut p: Vec<(u16, String)> = own.iter().map(|(_, _, idx, _, t)| (*idx, t.clone())).collect();
            p.sort();
            p
        };
        // A valve's addresses are one per solenoid.
        let valve = q
            .fndefs()
            .get(function.def)
            .is_some_and(|d| d.item.contact_kind == ew_schema::ContactKind::Valve);
        if own.is_empty() {
            if let (true, Some(device)) = (valve, function.device) {
                let mut others: Vec<Id<Function>> =
                    q.idx().functions_of_device(device).filter(|f| f != key).collect();
                others.sort();
                for f in others {
                    own.extend(collect(f, &|cp| !cp.physical));
                }
            }
        }
        // A valve on a multipin valve terminal: the outputs wired to its solenoids' plug pins; for its coil
        // function the output of that solenoid.
        if own.is_empty()
            && let Some(device) = function.device
        {
            let kind = q.fndefs().get(function.def).map(|d| d.item.contact_kind.clone());
            let solenoids: Vec<String> = match kind {
                Some(ew_schema::ContactKind::Valve) => {
                    let parts = q.parts();
                    q.devices()
                        .get(device)
                        .and_then(|d| {
                            d.parts.iter().find_map(|u| {
                                valve_solenoids(&parts.get(u.part.copy)?.item)
                                    .map(|s| s.iter().map(|x| x.as_str().to_owned()).collect())
                            })
                        })
                        .unwrap_or_default()
                }
                Some(ew_schema::ContactKind::Coil) => q
                    .get::<crate::FunctionCps>(*key)
                    .iter()
                    .filter(|c| !c.physical)
                    .map(|c| c.designation.clone())
                    .take(1)
                    .collect(),
                _ => Vec::new(),
            };
            for s in solenoids {
                let rank = match s.as_str() {
                    "14" => 0,
                    "12" => 1,
                    _ => 2,
                };
                if let Some(text) = crate::wired_solenoid_channel(q, device, &s).and_then(address) {
                    own.push((rank, *key, 0, s.clone(), text));
                }
            }
        }
        own.sort();
        let solenoids = if valve {
            own.iter().map(|(_, _, _, d, t)| (d.clone(), t.clone())).collect()
        } else {
            Vec::new()
        };
        let mut texts: Vec<String> = own.into_iter().map(|(_, _, _, _, t)| t).collect();
        if texts.is_empty() {
            let targeted = q.get::<ChannelsByTarget>(());
            // A sensor's mark prints its input's address, plugged or wired (doc 11 §3.4 rule 10).
            let mark_input = || {
                let device = function.device?;
                (crate::mark_function(q, device) == Some(*key))
                    .then(|| crate::sensor_input(q, device))
                    .flatten()
            };
            if let Some(targeting) = targeted.targets.get(key) {
                texts.extend(targeting.iter().filter_map(|c| address(*c)));
            } else if let Some(input) = mark_input() {
                texts.extend(address(input.channel));
            } else if let Some(passing) = targeted.terminals.get(key) {
                // FR-PLC-018's option: a terminal on a traced path prints the channel's address
                if q.get::<crate::DrawingSettingsQ>(()).plc_address_at_terminals {
                    texts.extend(passing.iter().filter_map(|c| address(*c)));
                }
            }
        }
        let text = (!texts.is_empty()).then(|| texts.join(" / "));
        Arc::new(PlcAddressTexts {
            text,
            pins,
            solenoids,
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// plc_rows(station)

/// One row of the PLC overview and the I/O list (doc 10 §5): one channel with everything derived.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlcRow {
    /// The station.
    pub station: Id<Device>,
    /// The module device.
    pub module: Id<Device>,
    /// The module's slot.
    pub slot: Slot,
    /// The module's part copy (the one that supplies the PLC section).
    pub part: Option<Id<Part>>,
    /// The channel.
    pub channel: Id<Channel>,
    /// Its number.
    pub number: u16,
    /// Its kind.
    pub kind: ChannelKind,
    /// Its address.
    pub address: ChannelAddr,
    /// Its texts.
    pub text: ChannelText,
    /// Its target.
    pub target: Option<Id<Function>>,
    /// The target's device.
    pub target_device: Option<Id<Device>>,
    /// The representation of the bound coil (or of the target).
    pub rep: Option<Id<Representation>>,
    /// The bound CP, which the row links to (doc 10 §5).
    pub cp: Option<crate::CpRef>,
    /// The target's CP (the I/O list's target pin).
    pub target_pin: Option<crate::CpRef>,
    /// The terminals a traced signal passes.
    pub passed: Vec<crate::CpRef>,
    /// Whether the traced target was one of several candidates.
    pub ambiguous: bool,
    /// The data type of the channel's PLC tag ([`channel_data_type`]).
    pub data_type: Option<String>,
    /// The signal range.
    pub signal_range: Option<String>,
    /// The effective state.
    pub state: EffectiveState,
}

/// `plc_rows(station)`: the channels of a station's modules, by slot then channel number (doc 10 §5).
#[derive(Debug)]
pub struct PlcRows;

impl Query for PlcRows {
    type Key = Id<Device>;
    type Value = Vec<PlcRow>;
    const FAMILY: &'static str = "plc_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<PlcRow>> {
        let Some(cfg) = q
            .devices()
            .get(*key)
            .and_then(|d| d.aspects.plc_station.as_ref())
            .map(|s| s.config_project)
        else {
            return Arc::new(Vec::new());
        };
        let order = q.get::<ModuleOrder>(cfg);
        let mut out = Vec::new();
        for m in order.iter().filter(|m| m.station == *key) {
            let part = module_part(q, m.module).map(|(c, _)| c.id);
            let channels = module_channels(q, m.module);
            let addresses = q.get::<ChannelAddresses>(m.module);
            let targets = q.get::<ChannelTargets>(m.module);
            let states = q.get::<ChannelStates>(m.module);
            let texts = q.get::<ChannelTexts>(m.module);
            for c in &channels {
                let target = targets.iter().find(|t| t.channel == c.id);
                out.push(PlcRow {
                    station: *key,
                    module: m.module,
                    slot: m.slot,
                    part,
                    channel: c.id,
                    number: c.number,
                    kind: c.kind.clone(),
                    address: addresses
                        .iter()
                        .find(|a| a.channel == c.id)
                        .map_or(ChannelAddr::Unresolved, |a| a.address.clone()),
                    text: texts
                        .iter()
                        .find(|(id, _)| *id == c.id)
                        .map(|(_, t)| t.clone())
                        .unwrap_or_default(),
                    target: target.and_then(|t| t.function),
                    target_device: target.and_then(|t| t.device),
                    rep: target.and_then(|t| t.rep),
                    cp: target.and_then(|t| t.cp),
                    target_pin: target.and_then(|t| t.pin),
                    passed: target.map(|t| t.passed.clone()).unwrap_or_default(),
                    ambiguous: target.is_some_and(|t| t.ambiguous),
                    data_type: channel_data_type(q, m.module, c),
                    signal_range: c.signal_range.as_ref().map(|s| s.as_str().to_owned()),
                    state: states
                        .iter()
                        .find(|(id, _)| *id == c.id)
                        .map_or(EffectiveState::Spare, |(_, s)| *s),
                });
            }
        }
        Arc::new(out)
    }
}

/// The stations of the project, in (configuration project, order, ID) order.
pub fn stations(q: &Q) -> Vec<Id<Device>> {
    let mut out: Vec<(Id<PlcConfigProject>, bool, u32, Id<Device>)> = q
        .devices()
        .iter()
        .filter_map(|(id, d)| {
            let s = d.aspects.plc_station.as_ref()?;
            Some((s.config_project, s.order.is_none(), s.order.unwrap_or(0), id))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, _, _, id)| id).collect()
}
