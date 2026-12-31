// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout queries of the MVP (doc 12 §2.6): `mountable(dev)`, `unplaced(space)`,
//! `placement_geometry(p)`, `rail_occupancy(carrier)`, `layout_label(p)` (D10's text) and
//! `carrier_geometry(carrier)`.
//!
//! Every value is integer nanometres in the frame of the mounting surface (`u` right, `v` up), exact: carriers are
//! axis-parallel and turns are quarter turns, so footprints are axis-parallel rectangles computed in i128 and rounded
//! never. Nothing here is stored: a footprint, a label, the unplaced list and an occupancy are derived from the
//! placement records and the part data each time (doc 12 §2.3, "what is never stored").

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_rds::Aspect;
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, CategoryKey, Device, Enclosure, Function, LayoutSpace,
    LibCopy, MechData, MountKind, MountingSurface, Page, Part, PartRef, PartUse, Placement, Realisation,
    Realised, StructureNode,
};
use ew_units::{Nm, Pt2, Rect};

use super::carrier::{PathError, RailAxis, check_path, path_length};
use super::fit::Profile;
use super::pose::{Quarter, clip_offset};
use crate::Q;
use crate::query::{Policy, Query};
use crate::structure::{DevicesByStructure, PageDisplayStructure, StructureOf, structure_parent};
use crate::tag::DeviceTag;

/// The side of the unknown footprint: a 20 × 20 mm square about the pose.
pub const UNKNOWN_SIDE: i64 = 20_000_000;

/// Whether a FnDef category is an earth point, a symbol that stands for a connection to earth: `EarthingBar / <kind>
/// / Point`, protective earth (`ew.fn.pe`), functional earth (`ew.fn.fe`) and any other kind of the family (signal
/// ground, chassis, equipotential bonding).
pub fn is_earth_point(category: &CategoryKey) -> bool {
    let (a, _, c) = category;
    a.as_str() == "EarthingBar" && c.as_str() == "Point"
}

/// Whether the function `f` is a bar or a point of the family `EarthingBar`.
pub fn is_earthing(q: &Q, f: Id<Function>) -> bool {
    let def = q.functions().get(f).and_then(|f| q.fndefs().get(f.def));
    def.is_some_and(|d| d.item.category.0.as_str() == "EarthingBar")
}

/// Whether the device of the function `f` may carry an earth on to others (doc 08 §3.7): a terminal, an earthing bar or
/// an earth symbol. Any other device takes the earth of those behind it along when it is taken out.
pub fn carries_earth(q: &Q, f: Id<Function>) -> bool {
    is_earthing(q, f)
        || q.functions()
            .get(f)
            .and_then(|f| q.devices().get(f.device?))
            .is_some_and(|d| d.aspects.terminal.is_some())
}

/// Whether a device is an earth connection (D8 case 8): it has functions, every one drawn with an earth point
/// ([`is_earth_point`]), and no part use. Nothing of it is bought or mounted on its own: EW-CORE-041 asks no part of
/// it and the layout exempts it, and the Devices list says what it is. A person who gives it a part makes it a
/// device like any other.
pub fn is_earth_connection(q: &Q, device: &Device) -> bool {
    let (fns, fndefs) = (q.functions(), q.fndefs());
    let mut functions = q.idx().functions_of_device(device.id).peekable();
    device.parts.is_empty()
        && functions.peek().is_some()
        && functions.all(|f| {
            fns.get(f)
                .and_then(|f| fndefs.get(f.def))
                .is_some_and(|d| is_earth_point(&d.item.category))
        })
}

// ---------------------------------------------------------------------------------------------------------
// Shared reads

/// The layout space of a location: the one whose `location` is the node; with two (an MVP limit EW-LAY-010
/// reports) the one with the smallest ID.
pub fn space_of_location(q: &Q, location: Id<StructureNode>) -> Option<Id<LayoutSpace>> {
    q.table::<LayoutSpace>()
        .iter()
        .filter(|(_, s)| s.location == location)
        .map(|(id, _)| id)
        .min()
}

/// The device's own location node (its resolved `+` aspect); `None` without one or on a structure cycle.
pub(crate) fn location_of(q: &Q, device: Id<Device>) -> Option<Id<StructureNode>> {
    q.try_get::<StructureOf>(device).ok()?.node(Aspect::Location)
}

/// The mechanical data of a part copy.
fn mech_of(q: &Q, part: Id<Part>) -> Option<&MechData> {
    q.table::<LibCopy<Part>>()
        .get(part)
        .and_then(|c| c.item.mech.as_ref())
}

/// The mount kind of a part use's part (`None`: the part has no `mech.mount_kind`, or the copy is missing).
fn mount_kind_of(q: &Q, part: &PartRef) -> Option<MountKind> {
    mech_of(q, part.copy).and_then(|m| m.mount_kind.clone())
}

/// The terminals of a strip in strip order (`seq`, then ID).
pub(crate) fn strip_terminals(q: &Q, strip: Id<Device>) -> Vec<Arc<Device>> {
    let devices = q.devices();
    let mut out: Vec<Arc<Device>> = q
        .idx()
        .terminals_of_strip(strip)
        .filter_map(|t| devices.get(t).cloned())
        .collect();
    out.sort_by_key(|t| (t.aspects.terminal.as_ref().map_or(0, |a| a.seq), t.id));
    out
}

/// Whether a device is a strip with terminals (D8 case 3): it is placed as one placement without a part.
fn is_strip_with_terminals(q: &Q, device: &Device) -> bool {
    device.aspects.strip.is_some() && q.idx().terminals_of_strip(device.id).next().is_some()
}

/// The primary mountable part of a device (D8 cases 5 and 7), as `layout.place` writes it: the first part use whose
/// part mounts, else the first whose part has no mount kind; `None` for a strip with terminals, a device without parts
/// and one whose parts all mount on their parent or not at all. A question about the device with no placement in hand
/// (what placing it now places); a placement's part is its [`realisation`].
pub fn primary_part(q: &Q, device: &Device) -> Option<PartRef> {
    primary_use(q, device).map(|u| u.part)
}

/// The part use of [`primary_part`], with its added-part number ([`Device::primary_index`]).
pub fn primary_use(q: &Q, device: &Device) -> Option<PartUse> {
    primary_index(q, device).map(|i| device.parts[i].clone())
}

/// The index of [`primary_use`] in the device's `parts`: the input of the one assignment ([`realisation`]).
fn primary_index(q: &Q, device: &Device) -> Option<usize> {
    device.primary_index(is_strip_with_terminals(q, device), |p| mount_kind_of(q, p))
}

/// A part use of `device` as every text names it to a person (the Unplaced devices rows, EW-LAY-001 and EW-LAY-003, the
/// assembly list, the Realised part row): its printed part number, and for an added part of a copy the device uses
/// more than once its number after it ("EW-GEN-MCB-4 (added part 2)"), so that two identical blocks read apart; the
/// device's own use, and an added part of a copy it uses once, by the part number alone. The use is named as a
/// placement names it (`part`, `added`), so one that left the device reads by what the placement names.
pub fn use_name(q: &Q, device: &Device, part: &PartRef, added: Option<u16>) -> ew_l10n::Text {
    let number = crate::printed_number(q, part);
    match shared_added(device, part, added) {
        Some(n) => added_use_name(number, n),
        None => ew_l10n::Text::bare(ew_l10n::TextArg::Plain(number)),
    }
}

/// An added part by its part number and its added-part number, as [`use_name`] names one of two of one copy
/// ("EW-GEN-MCB-4 (added part 2)").
pub fn added_use_name(number: String, n: u16) -> ew_l10n::Text {
    text!("word-added-use", number, n.to_string())
}

/// The added-part number [`use_name`] prints after the part number: `added` where `device` has another use of the copy
/// of `part`; `None` where the part number alone names the use.
pub fn shared_added(device: &Device, part: &PartRef, added: Option<u16>) -> Option<u16> {
    added.filter(|_| (device.parts.iter()).any(|u| u.part.copy == part.copy && u.added != added))
}

/// What identifies a part use of a device among its others: its copy and its added-part number (two identical
/// auxiliary blocks are two uses).
pub fn use_key(u: &PartUse) -> (Id<Part>, Option<u16>) {
    (u.part.copy, u.added)
}

/// The part use the placement `pl` of `device` realises (doc 12 §2.3): its share of the one assignment of the device's
/// placements to its part uses ([`Device::realised_uses`]; `pl` as given, beside the device's other placements), the
/// one answer every reader takes, so that no two placements stand for one part use. `None` for the device's own place
/// without a part (a strip, a device without a part, one whose own part was cleared) and a placement left without a
/// use ([`realises_nothing`]).
pub fn realised_use(q: &Q, device: &Device, pl: &Placement) -> Option<PartUse> {
    realised_index(q, device, pl).map(|i| device.parts[i].clone())
}

/// The placement `pl` in a sentence, its device named `tag`: the tag alone, and for an added part's own placement the
/// part after it ("-102F1's AUX-W", [`use_name`]), so that a line about a block that stands by itself never names its
/// device's own place.
pub fn placement_words(q: &Q, pl: &Placement, tag: ew_l10n::TextArg) -> ew_l10n::TextArg {
    let Some(device) = q.devices().get(pl.device) else {
        return tag;
    };
    match realised_use(q, device, pl) {
        Some(u) if u.added.is_some() => {
            text!("placement-added", tag, use_name(q, device, &u.part, u.added)).into()
        }
        _ => tag,
    }
}

/// [`realised_use`] as the index of the use in the device's `parts`.
pub fn realised_index(q: &Q, device: &Device, pl: &Placement) -> Option<usize> {
    realisation(q, device, pl).realised.index()
}

/// What the placement `pl` of `device` stands for: its share of the one assignment ([`Device::realised_uses`]; `pl` as
/// given, beside the device's other placements) and the part that goes with it ([`Realisation`]): the realised use's,
/// none for the device's own place without a part (the unknown size, "—"), the part it names where it realises
/// nothing. The one answer to "which part does this placement stand for": its footprint, its legend row, its Realised
/// part row, Replace part…, the checks and the commands that measure it ask it, never the device's primary part.
pub fn realisation(q: &Q, device: &Device, pl: &Placement) -> Realisation {
    let table = q.table::<Placement>();
    let mut rows: Vec<&Placement> = (q.idx().placements_of_device(device.id))
        .filter(|p| *p != pl.id)
        .filter_map(|p| table.get(p).map(|r| &**r))
        .collect();
    rows.push(pl);
    let nothing = || Realisation {
        realised: Realised::Nothing,
        part: pl.part.clone(),
        added: pl.added,
    };
    (device.realised_uses(&rows, primary_index(q, device)).pop()).unwrap_or_else(nothing)
}

/// Whether the placement `pl` of `device` realises nothing ([`Realised::Nothing`]): it names a part use the device does
/// not have, or stands for one another placement realises (EW-LAY-003). Such a placement carries no pins and places
/// nothing in Unplaced devices.
pub fn realises_nothing(q: &Q, device: &Device, pl: &Placement) -> bool {
    realisation(q, device, pl).realised == Realised::Nothing
}

/// The device's place in the cabinet (doc 12 §2.7): of its placements, the one that realises its own place without a
/// part ([`Realised::Place`]), else the one that realises its primary use ([`primary_use`]; an added part's where the
/// device has no own place, placed by its number), one of the whole device before one of a function placed on its own,
/// then by ID. `None`: the device is not placed, whatever its further part uses (a door coupling handle, an added
/// block placed beside its place) have. The one answer to "is this device placed" (Unplaced devices, EW-LAY-001, the
/// quick fix of EW-LAY-003, Auto-fill rail) and to "which placement stands for the device" (its own pins, its label).
pub fn device_placement(q: &Q, device: &Device) -> Option<Id<Placement>> {
    let table = q.table::<Placement>();
    let rows: Vec<&Placement> = (q.idx().placements_of_device(device.id))
        .filter_map(|p| table.get(p).map(|r| &**r))
        .collect();
    let primary = primary_index(q, device);
    let realised = device.realised_uses(&rows, primary);
    (rows.iter().zip(&realised))
        .filter(|(_, r)| {
            r.realised == Realised::Place || (primary.is_some() && r.realised.index() == primary)
        })
        .min_by_key(|(pl, r)| (pl.function.is_some(), r.realised != Realised::Place, pl.id))
        .map(|(pl, _)| pl.id)
}

/// The index in `device.parts` of the part use that `device`'s own row names in the assembly list and the layout
/// legend (when no placement realises a specific use):
/// - for an enclosure's device, the first use whose part has an enclosure section, else its own part (`added: None`);
/// - for a mounting surface's device, the first use whose part has a mounting-plate section, else its own part;
/// - for a strip with terminals, none (its own row lists its terminals, not a part use);
/// - for any other device (a regular device, a parent-mounted device or a terminal), [`primary_index`], else its own
///   part (`added: None`).
pub(crate) fn owner_part_index(q: &Q, device: &Device) -> Option<usize> {
    let parts = q.parts();
    if q.table::<Enclosure>().iter().any(|(_, e)| e.device == device.id) {
        return device
            .parts
            .iter()
            .position(|u| {
                parts
                    .get(u.part.copy)
                    .is_some_and(|c| c.item.sections.enclosure.is_some())
            })
            .or_else(|| device.parts.iter().position(|u| u.added.is_none()));
    }
    if q.table::<MountingSurface>()
        .iter()
        .any(|(_, s)| s.device == Some(device.id))
    {
        return device
            .parts
            .iter()
            .position(|u| {
                parts
                    .get(u.part.copy)
                    .is_some_and(|c| c.item.sections.mounting_plate.is_some())
            })
            .or_else(|| device.parts.iter().position(|u| u.added.is_none()));
    }
    if is_strip_with_terminals(q, device) {
        return None;
    }
    primary_index(q, device).or_else(|| device.parts.iter().position(|u| u.added.is_none()))
}

/// The part use of [`owner_part_index`]: the part `device`'s own row prints in the assembly list and the layout legend.
pub fn owner_part(q: &Q, device: Id<Device>) -> Option<PartRef> {
    let dev = q.devices().get(device)?;
    owner_part_index(q, dev).map(|i| dev.parts[i].part.clone())
}

/// The part uses of `device` that have no row of their own (neither realised by a placement, nor named by the owner's
/// own row [`owner_part_index`], nor given a place of their own by [`Mountable`] — placed or waiting in [`Unplaced`],
/// nor promoted to a strip's end brackets) and therefore stand under their owner in the assembly list and the layout's
/// legend.
///
/// Answers for every cabinet owner uniformly: a regular device (with or without a part of its own, placed or unplaced),
/// an enclosure, a mounting plate, a terminal strip (whose first `Add part…` use has `added: None`) and a single
/// terminal. A cable's added parts are not cabinet items and return empty.
///
/// When `placement` is `Some(p)`, only the owner's own placement ([`device_placement`]) carries them, so a separate
/// placement of a door handle or of another part does not repeat them. Empty for a missing or not-fitted device.
pub fn fitted_added_parts(q: &Q, device: Id<Device>, placement: Option<Id<Placement>>) -> Vec<PartUse> {
    if !crate::is_fitted(q, device) {
        return Vec::new();
    }
    let Some(dev) = q.devices().get(device) else {
        return Vec::new();
    };
    if dev.aspects.cable.is_some() {
        return Vec::new();
    }
    if let Some(p) = placement
        && device_placement(q, dev) != Some(p)
    {
        return Vec::new();
    }
    let mut named: BTreeSet<usize> = BTreeSet::new();
    let table = q.table::<Placement>();
    for p in q.idx().placements_of_device(device) {
        if let Some(pl) = table.get(p)
            && let Some(i) = realised_index(q, dev, pl)
        {
            named.insert(i);
        }
    }
    if let Some(i) = owner_part_index(q, dev) {
        named.insert(i);
    }
    if let Mountability::Mountable { uses, .. } = q.get::<Mountable>(device).as_ref() {
        for u in uses {
            if let Some(i) = dev.parts.iter().position(|p| use_key(p) == use_key(u)) {
                named.insert(i);
            }
        }
    }
    if let Some(crate::BracketFrom::PartUse(i)) = crate::strip_bracket(q, dev).map(|b| b.from) {
        named.insert(i);
    }
    let parts = q.parts();
    dev.parts
        .iter()
        .enumerate()
        .filter(|(i, u)| !named.contains(i) && parts.contains(u.part.copy))
        .map(|(_, u)| u.clone())
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// mountable(dev)

/// Why a device is exempt from the layout (D8, doc 12 §2.7).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Exempt {
    /// It is not fitted ([`crate::is_fitted`]), whatever it is.
    NotFitted,
    /// Case 2: the device of an enclosure or of a mounting surface: it is the layout (-UC1, -UC1-U1).
    Layout,
    /// Case 4: a terminal of a strip, placed through its strip.
    Terminal,
    /// Case 4: a cable.
    Cable,
    /// Case 4: a device without functions (nothing is drawn or wired; a PLC configuration device is one).
    NoFunctions,
    /// Case 6: every part use mounts on its parent or not at all (the valves, the DP plug -3X1).
    WithParent,
    /// Case 5: it stands in a port of another device ([`crate::mounted_port`]), which holds it, whatever its part says
    /// of its mounting: a flow control in a cylinder's port, a gauge or a silencer of one's own whose part says
    /// nothing.
    InPort,
    /// Case 6: a device of a kind no layout places, with a part or without (a cylinder, a sensor on one, a flow control:
    /// -201M1, -201B1), which sits on the machine or in its lines ([`crate::part_fields`]'s declaration of the kinds).
    OnTheMachine,
    /// Case 8: an earth connection ([`is_earth_connection`]: no part use and every function an earth point, FnDef
    /// category `EarthingBar/<kind>/Point`): -XPE.
    PePoint,
}

/// How a mountable device is placed (D8 cases 3, 5, 7 and 9).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MountAs {
    /// Case 3: a strip with terminals, placed as one placement; its footprint is its terminals'.
    Strip,
    /// Case 5: a part use with a mount kind other than `none` and `on_parent`; it is the primary part.
    Part,
    /// Case 7: part uses without a mount kind; the first is the primary part and the footprint is unknown.
    PartWithoutMountKind,
    /// Case 9: no part use; the footprint is unknown.
    NoPart,
}

/// The value of [`Mountable`]: what the layout expects of a device (D8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Mountability {
    /// Case 1: the device's location has no layout space (or it has no location, or a missing device): the layout
    /// does not consider it.
    NotConsidered,
    /// Exempt for the reason given.
    Exempt(Exempt),
    /// Mountable: it must appear in the layout of its location.
    Mountable {
        /// How it is placed.
        how: MountAs,
        /// The primary part use (cases 5 and 7); `None` for a strip and a device without parts.
        primary: Option<PartUse>,
        /// Each part use to place, in the device's order (case 5: the primary part, every other part use that goes
        /// in a cut-out, so -101Q1's switch and its door coupling handle, and every added part that mounts by itself;
        /// case 7: the primary alone); empty for a strip and a device without parts.
        uses: Vec<PartUse>,
    },
}

impl Mountability {
    /// Whether the device must appear in the layout.
    pub fn is_mountable(&self) -> bool {
        matches!(self, Mountability::Mountable { .. })
    }
}

/// `mountable(dev)`: the mountable predicate as built (doc 12 §2.7) of a device that is fitted ([`crate::is_fitted`]; one
/// that is not is exempt), first match wins:
///
/// 1. a device whose location has no layout space: not considered (supplied by others, waits for its
///    attribute);
/// 2. the device of an enclosure or of a surface: exempt;
/// 3. a strip with terminals: mountable, placed as a strip;
/// 4. a terminal of a strip, a cable, a device without functions (EW-CORE-041's predicates): exempt;
/// 5. a device that stands in a port of another one ([`crate::mounted_port`]) and has no place of its own: exempt, held
///    by that port; else a part use whose part has a mount kind other than `none` and `on_parent`: mountable, the first
///    such use is the primary part, and every other part use that goes in a cut-out (a door coupling handle) and every
///    added part that mounts by itself (an auxiliary block on the rail) is to be placed as well;
/// 6. part uses that are all `on_parent` or `none`: exempt, and so is a device of a kind no layout places (a cylinder, a
///    gripper or a drive, a sensor on a cylinder or in a line, a flow or check valve), with a part or without;
/// 7. part uses without a mount kind: mountable, unknown footprint;
/// 8. an earth connection (no part use and every function an earth point, [`is_earth_connection`]): exempt;
/// 9. otherwise (no part): mountable, unknown footprint.
///
/// Assembly children are not exempt by being children: the valve terminal's members are placed or reported in their
/// own right, and "with its parent" holds only through `on_parent`.
#[derive(Debug)]
pub struct Mountable;

impl Query for Mountable {
    type Key = Id<Device>;
    type Value = Mountability;
    const FAMILY: &'static str = "mountable";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<Mountability> {
        Arc::new(mountability(q, *key))
    }
}

fn mountability(q: &Q, dev: Id<Device>) -> Mountability {
    let Some(device) = q.devices().get(dev).cloned() else {
        return Mountability::NotConsidered;
    };
    // 1
    let Some(location) = location_of(q, dev) else {
        return Mountability::NotConsidered;
    };
    if super::cabinet_of(q, location).is_none() {
        return Mountability::NotConsidered;
    }
    mountability_of_kind(q, dev, &device)
}

/// Memoised set of device IDs that are the device of an `Enclosure` or a `MountingSurface`, so `Mountable`
/// avoids scanning both tables for every device queried.
#[derive(Debug)]
pub struct LayoutExemptDevices;

impl Query for LayoutExemptDevices {
    type Key = ();
    type Value = BTreeSet<Id<Device>>;
    const FAMILY: &'static str = "layout_exempt_devices";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<BTreeSet<Id<Device>>> {
        let mut out = BTreeSet::new();
        for (_, e) in q.table::<Enclosure>().iter() {
            out.insert(e.device);
        }
        for (_, s) in q.table::<MountingSurface>().iter() {
            if let Some(d) = s.device {
                out.insert(d);
            }
        }
        Arc::new(out)
    }
}

/// Whether a mount kind of the device's parts mounts it in a cabinet in its own right (D8 case 5).
fn a_part_mounts(q: &Q, device: &Device) -> bool {
    (device.parts.iter()).any(|u| mount_kind_of(q, &u.part).as_ref().is_some_and(MountKind::mounts))
}

/// `cabinets()` (doc 13 §2.1): every location a cabinet holds, with that cabinet's location, the nearest at or above it
/// that a layout space lays out: a location contains every location under it (the door at +CAB+DOOR is in +CAB), one
/// with a layout space of its own (a field box) apart. Read through [`super::cabinet_of`]. Policy Memo.
#[derive(Debug)]
pub struct Cabinets;

impl Query for Cabinets {
    type Key = ();
    type Value = BTreeMap<Id<StructureNode>, Id<StructureNode>>;
    const FAMILY: &'static str = "cabinets";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Self::Value> {
        let laid = super::laid_locations(q);
        let nodes = q.structure_nodes();
        let holder = |node: Id<StructureNode>| {
            // As many steps as there are nodes: a parent cycle no valid snapshot holds ends.
            std::iter::successors(Some(node), |n| nodes.get(*n)?.parent)
                .take(nodes.len())
                .find(|n| laid.contains(n))
        };
        Arc::new(nodes.ids().filter_map(|n| Some((n, holder(n)?))).collect())
    }
}

/// `on_machine()` (doc 12 §2.7, *On the machine*): the devices that stand on the machine, outside every cabinet whatever
/// their location: the actuators ([`crate::is_actuator`]) and the sensors mounted on them. A person's own word goes
/// before it: an actuator with a placement in a layout, or whose part mounts in a cabinet, stands where its location
/// says, and its sensors with it. Read by [`super::device_place`] alone (and swept by `ew verify-derived`), from which
/// everything that asks where a device stands follows. Policy Memo.
#[derive(Debug)]
pub struct OnMachine;

impl Query for OnMachine {
    type Key = ();
    type Value = BTreeSet<Id<Device>>;
    const FAMILY: &'static str = "on_machine";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<BTreeSet<Id<Device>>> {
        let mut out = BTreeSet::new();
        for (id, device) in q.devices().iter() {
            if crate::is_actuator(q, id)
                && q.idx().placements_of_device(id).next().is_none()
                && !a_part_mounts(q, device)
            {
                out.insert(id);
                out.extend(crate::sensors_of(q, id).into_iter().map(|m| m.sensor));
            }
        }
        Arc::new(out)
    }
}

/// Whether no layout places the device by its kind (D8 case 6): the pneumatic kind of its main function is one of those
/// that sit on the machine or in its lines.
fn is_kind_no_layout_places(q: &Q, dev: Id<Device>) -> bool {
    (*q.get::<crate::MainFunction>(dev))
        .and_then(|f| q.fndefs().get(q.functions().get(f)?.def))
        .and_then(|d| {
            let (first, second, _) = &d.item.category;
            crate::part_fields::PneuKind::of_function(first.as_str(), second.as_str())
        })
        .is_some_and(crate::part_fields::no_layout_places)
}

/// Steps 2 to 9 of [`Mountable`]: what the device is mountable as, wherever it is located.
fn mountability_of_kind(q: &Q, dev: Id<Device>, device: &Device) -> Mountability {
    if !crate::is_fitted(q, dev) {
        return Mountability::Exempt(Exempt::NotFitted);
    }
    // 2
    if q.get::<LayoutExemptDevices>(()).contains(&dev) {
        return Mountability::Exempt(Exempt::Layout);
    }
    // 3
    if is_strip_with_terminals(q, device) {
        return Mountability::Mountable {
            how: MountAs::Strip,
            primary: None,
            uses: Vec::new(),
        };
    }
    // 4
    if device.aspects.terminal.is_some() {
        return Mountability::Exempt(Exempt::Terminal);
    }
    if device.aspects.cable.is_some() {
        return Mountability::Exempt(Exempt::Cable);
    }
    let functions: Vec<_> = q.idx().functions_of_device(dev).collect();
    if functions.is_empty() {
        return Mountability::Exempt(Exempt::NoFunctions);
    }
    let kinds: Vec<Option<MountKind>> = device.parts.iter().map(|u| mount_kind_of(q, &u.part)).collect();
    // The primary part where it mounts by itself, the uses without an added-part number first ([`primary_index`]).
    let primary = primary_index(q, device).filter(|i| kinds[*i].as_ref().is_some_and(MountKind::mounts));
    let with_parent = primary.is_none() && !kinds.is_empty() && kinds.iter().all(Option::is_some);
    // 5: one whose every part mounts on its parent is asked for that parent first (6), which `on_what` names.
    if !with_parent && device_placement(q, device).is_none() && crate::mounted_port(q, dev).is_some() {
        return Mountability::Exempt(Exempt::InPort);
    }
    if !device.parts.is_empty() {
        // 5
        if let Some(i) = primary {
            // The primary part, and beside it each part use that goes in a cut-out (a door coupling handle beside
            // its switch) and each added part that mounts by itself (an auxiliary block on the rail). A further rail
            // or screwed part use of the device's own is not one to place: an existing project with two such parts on
            // one device reads as before (the owner's to decide, doc 12 §2.7 rule 5).
            let uses = device
                .parts
                .iter()
                .zip(&kinds)
                .enumerate()
                .filter(|(j, (u, k))| {
                    *j == i
                        || *k == &Some(MountKind::DoorCutout)
                        || (u.added.is_some() && k.as_ref().is_some_and(MountKind::mounts))
                })
                .map(|(_, (u, _))| u.clone())
                .collect();
            return Mountability::Mountable {
                how: MountAs::Part,
                primary: Some(device.parts[i].clone()),
                uses,
            };
        }
        // 6
        if with_parent {
            return Mountability::Exempt(Exempt::WithParent);
        }
        if is_kind_no_layout_places(q, dev) {
            return Mountability::Exempt(Exempt::OnTheMachine);
        }
        // 7
        let first = primary_index(q, device).unwrap_or(0);
        let primary = device.parts[first].clone();
        return Mountability::Mountable {
            how: MountAs::PartWithoutMountKind,
            primary: Some(primary.clone()),
            uses: vec![primary],
        };
    }
    // 6, without a part
    if is_kind_no_layout_places(q, dev) {
        return Mountability::Exempt(Exempt::OnTheMachine);
    }
    // 8
    if is_earth_connection(q, device) {
        return Mountability::Exempt(Exempt::PePoint);
    }
    // 9
    Mountability::Mountable {
        how: MountAs::NoPart,
        primary: None,
        uses: Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------
// unplaced(space)

/// One entry of [`Unplaced`]: a device that is not placed, or a part use of it that waits beside its place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnplacedUse {
    /// The device.
    pub device: Id<Device>,
    /// The part use that waits: for the device itself its primary use (`None` for a strip and a device without parts),
    /// else the use beside its place (a door coupling handle, an added block).
    pub part: Option<PartUse>,
    /// Whether the device itself waits ([`device_placement`] gives none): named as the device ("-102F1 is not placed"),
    /// placed by `layout.place` without a part, offered to Auto-fill rail. Else a part use of a placed device, or a
    /// further one beside the device that waits as well: named with its part.
    pub device_waits: bool,
}

/// `unplaced(space)`: each device the space's cabinet holds ([`super::cabinet_of`]) that is not placed and each part use to place that no
/// placement realises ([`UnplacedUse`]), in natural order of the device's full tag (then ID), then the part use's order
/// (FR-LAY-001, FR-LAY-013; doc 12 §2.6, §2.7 rule 5). A strip and a device without parts are one entry without a part
/// use.
///
/// A device belongs to the space when it lies inside the cabinet of the space's location ([`super::device_place`]) and
/// the space is that location's layout space ([`space_of_location`]); a device of another location and one on the machine
/// are never listed. The device waits while it has
/// no place ([`device_placement`]: a placement wherever it sits, one in another location's space being EW-LAY-004's), in
/// the row of its primary use; each further use to place waits while no placement realises it ([`realisation`]: a main
/// switch's door handle, one of two identical auxiliary blocks), and so does a primary added part beside the device's
/// own place without a part (its own part cleared, then a block added). A placement left without a use
/// ([`realises_nothing`]: EW-LAY-003) places none. So placing the handle first leaves the switch listed, the device
/// waiting. The listed and the realised uses never meet, and together they are the uses to place. A missing space lists
/// nothing.
#[derive(Debug)]
pub struct Unplaced;

impl Query for Unplaced {
    type Key = Id<LayoutSpace>;
    type Value = Vec<UnplacedUse>;
    const FAMILY: &'static str = "unplaced";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<UnplacedUse>> {
        let Some(space) = q.table::<LayoutSpace>().get(*key).cloned() else {
            return Arc::new(Vec::new());
        };
        if space_of_location(q, space.location) != Some(*key) {
            return Arc::new(Vec::new());
        }
        let by_node = q.get::<DevicesByStructure>(());
        let mut devices: Vec<(NaturalKey, Id<Device>)> = (by_node.iter())
            .filter(|(node, _)| super::cabinet_of(q, **node) == Some(space.location))
            .flat_map(|(_, devices)| devices)
            .copied()
            .filter(|d| super::device_place(q, Some(*d), Some(space.location)) == super::EndPlace::Inside)
            .map(|d| {
                let tag = q.get::<DeviceTag>(d);
                let full = tag.as_ref().as_ref().map_or("", |t| t.full.as_str());
                (natural_key(full), d)
            })
            .collect();
        devices.sort();
        devices.dedup_by_key(|(_, d)| *d);
        let placements = q.table::<Placement>();
        let mut out = Vec::new();
        for (_, d) in devices {
            let m = q.get::<Mountable>(d);
            let Mountability::Mountable { primary, uses, .. } = m.as_ref() else {
                continue;
            };
            let Some(device) = q.devices().get(d) else {
                continue;
            };
            let waits = device_placement(q, device).is_none();
            if uses.is_empty() {
                if waits {
                    out.push(UnplacedUse {
                        device: d,
                        part: None,
                        device_waits: true,
                    });
                }
                continue;
            }
            let primary = primary.as_ref().map(use_key);
            // The part use each placement realises ([`realisation`]).
            let realised: Vec<(Id<Part>, Option<u16>)> = (q.idx().placements_of_device(d))
                .filter_map(|p| placements.get(p))
                .filter_map(|p| realisation(q, device, p).realised.index())
                .map(|i| use_key(&device.parts[i]))
                .collect();
            for u in uses {
                let device_waits = waits && Some(use_key(u)) == primary;
                if device_waits || !realised.contains(&use_key(u)) {
                    out.push(UnplacedUse {
                        device: d,
                        part: Some(u.clone()),
                        device_waits,
                    });
                }
            }
        }
        Arc::new(out)
    }
}

/// The mountable devices that have no location and no place ([`device_placement`]) and do not stand on the machine, in
/// natural order of their full tag (then ID): the devices no layout space lists, which Auto-fill rail offers to give its
/// cabinet's location.
pub fn unlocated(q: &Q) -> Vec<Id<Device>> {
    by_tag(
        q,
        q.devices()
            .iter()
            .filter(|(d, _)| super::device_place(q, Some(*d), None) == super::EndPlace::Inside)
            .filter(|(d, device)| mountability_of_kind(q, *d, device).is_mountable())
            .filter(|(_, device)| device_placement(q, device).is_none())
            .map(|(d, _)| d),
    )
}

/// `devices` in natural order of their full tag (then ID).
fn by_tag(q: &Q, devices: impl IntoIterator<Item = Id<Device>>) -> Vec<Id<Device>> {
    let mut out: Vec<(NaturalKey, Id<Device>)> = (devices.into_iter())
        .map(|d| {
            let tag = q.get::<DeviceTag>(d);
            let full = tag.as_ref().as_ref().map_or("", |t| t.full.as_str());
            (natural_key(full), d)
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, d)| d).collect()
}

/// Who has no location yet (doc 12 §5.6): the fitted devices drawn on a wiring page (multi-line or single-line) without
/// one, whatever their part says of mounting, placed or not, by tag, each with whether it stands outside the cabinet
/// ([`stands_outside`]). A terminal, a child and a sensor on an actuator stand where their [`structure_parent`] does,
/// which is listed for them; a cable, which runs between places, and an earth connection are not listed.
pub fn unlocated_drawn(q: &Q) -> Vec<(Id<Device>, bool)> {
    let devices = q.devices();
    let without = |d: Id<Device>| location_of(q, d).is_none();
    let listed: BTreeSet<Id<Device>> = (devices.ids())
        .filter(|d| without(*d) && on_wiring_page(q, *d) && crate::is_fitted(q, *d))
        .filter_map(|d| {
            // As many steps as there are devices: a parent cycle no valid snapshot holds ends.
            std::iter::successors(Some(d), |d| structure_parent(q, *d).filter(|p| without(*p)))
                .take(devices.len())
                .last()
        })
        .filter(|d| {
            (devices.get(*d)).is_some_and(|x| x.aspects.cable.is_none() && !is_earth_connection(q, x))
        })
        .collect();
    (by_tag(q, listed).into_iter())
        .map(|d| (d, stands_outside(q, d)))
        .collect()
}

/// Whether a wiring page (multi-line or single-line) draws `device`.
fn on_wiring_page(q: &Q, device: Id<Device>) -> bool {
    let (pages, reps, idx) = (q.pages(), q.reps(), q.idx());
    idx.functions_of_device(device)
        .flat_map(|f| idx.reps_of_function(f))
        .filter_map(|r| pages.get(reps.get(r)?.page))
        .any(|p| {
            matches!(
                p.kind,
                ew_schema::PageType::MultiLine | ew_schema::PageType::SingleLine
            )
        })
}

/// The locations a supply comes from (an external reference names them: "+Supply"): no cabinet of the project stands
/// there.
pub fn supply_locations(q: &Q) -> BTreeSet<Id<StructureNode>> {
    q.external_refs().iter().filter_map(|(_, x)| x.location).collect()
}

/// Of the locations `of` takes, the one that most devices drawn on the wiring pages have; of equals the first in the
/// structure's order. Never a supply's; `None` where no device has one.
fn location_of_most(q: &Q, of: impl Fn(Id<StructureNode>) -> bool) -> Option<Id<StructureNode>> {
    let supplies = supply_locations(q);
    let mut count: BTreeMap<Id<StructureNode>, usize> = BTreeMap::new();
    for d in q.devices().ids().filter(|d| on_wiring_page(q, *d)) {
        if let Some(l) = location_of(q, d).filter(|l| !supplies.contains(l) && of(*l)) {
            *count.entry(l).or_default() += 1;
        }
    }
    crate::structure_order(q)
        .into_iter()
        .filter_map(|(l, _)| Some((*count.get(&l)?, l)))
        .rev()
        .max_by_key(|(n, _)| *n)
        .map(|(_, l)| l)
}

/// The location Create enclosure… means, opened on `page` (doc 12 §5.6). First match wins, a supply's counting only as
/// the first:
///
/// 1. that of the enclosure the page shows;
/// 2. the one the page prints in its title block ([`PageDisplayStructure`], typed or derived);
/// 3. the one most devices on the wiring pages have ([`location_of_most`]);
/// 4. the only one with an enclosure; with several none, which is the person's to choose;
/// 5. the first in the structure's order.
pub fn proposed_cabinet_location(q: &Q, page: Option<Id<Page>>) -> Option<Id<StructureNode>> {
    if let Some(shown) = page.and_then(|p| shown_location(q, p)) {
        return Some(shown);
    }
    let supplies = supply_locations(q);
    let printed = page.and_then(|p| q.get::<PageDisplayStructure>(p).node(Aspect::Location));
    if let Some(known) = (printed.filter(|l| !supplies.contains(l))).or_else(|| location_of_most(q, |_| true))
    {
        return Some(known);
    }
    let laid = super::laid_locations(q);
    let mut laid = laid.difference(&supplies);
    match (laid.next(), laid.next()) {
        (Some(_), Some(_)) => None,
        (Some(only), None) => Some(*only),
        (None, _) => {
            let nodes = q.structure_nodes();
            (crate::structure_order(q).into_iter().map(|(l, _)| l)).find(|l| {
                !supplies.contains(l)
                    && (nodes.get(*l))
                        .is_some_and(|n| matches!(n.aspect, ew_schema::Open::Known(Aspect::Location)))
            })
        }
    }
}

/// The location that devices outside the cabinet are proposed: of those outside every cabinet the one most devices on
/// the wiring pages have ([`location_of_most`]).
pub fn proposed_field_location(q: &Q) -> Option<Id<StructureNode>> {
    location_of_most(q, |l| super::cabinet_of(q, l).is_none())
}

/// Whether `device`, which has no location, stands outside the cabinet as far as the project says (doc 12 §5.6): the
/// guess the ticks of Set location… and Auto-fill rail… start from. First match wins:
///
/// 1. it stands on the machine ([`OnMachine`]): outside;
/// 2. its every wire and core ends past junctions and its own points at a terminal's field side or, as a cable's core,
///    at a device in the cabinet ([`hangs_outside`]): outside;
/// 3. a part of it declares how it mounts (rail, screws, cut-out, busbar): inside; its parts all declare that they are
///    not mounted: outside; a part mounted on another device, or one that says nothing, leaves it to the next rule;
/// 4. its category is field equipment (the category table's `field` flag, `ew_rds::category_flags`: a sensor, a motor):
///    outside; anything else: inside.
fn stands_outside(q: &Q, device: Id<Device>) -> bool {
    if q.get::<OnMachine>(()).contains(&device) || hangs_outside(q, device) {
        return true;
    }
    if let Some(d) = q.devices().get(device) {
        if a_part_mounts(q, d) {
            return false;
        }
        let not_mounted = |u: &PartUse| mount_kind_of(q, &u.part) == Some(MountKind::None);
        if !d.parts.is_empty() && d.parts.iter().all(not_mounted) {
            return true;
        }
    }
    let (functions, fndefs) = (q.functions(), q.fndefs());
    q.idx().functions_of_device(device).any(|f| {
        (functions.get(f))
            .and_then(|f| fndefs.get(f.def))
            .is_some_and(|def| ew_rds::category_flags(def.item.category.0.as_str()).field)
    })
}

/// Whether every wire and core from `device`, one at least, ends past junctions and its own points
///
/// - at a terminal's field side (its strip's `field_side`), or
/// - as a cable's core at a device in the cabinet: one of a cabinet's location, or without a location with a wire of
///   its own (a drive with its supply, whose motor hangs on the cable alone).
fn hangs_outside(q: &Q, device: Id<Device>) -> bool {
    use ew_model::EndpointKey;
    let (connections, functions, devices) = (q.connections(), q.functions(), q.devices());
    let in_cabinet = |f: Id<ew_schema::Function>| {
        let Some(d) = functions.get(f).and_then(|f| f.device) else {
            return false;
        };
        match location_of(q, d) {
            Some(l) => super::cabinet_of(q, l).is_some(),
            None => q.idx().functions_of_device(d).any(|f| {
                q.idx()
                    .connected_cps_of_function(f)
                    .into_iter()
                    .flat_map(|(idx, _)| q.idx().connections_at_cp(f, idx).collect::<Vec<_>>())
                    .filter_map(|c| connections.get(c))
                    .any(|c| matches!(c.kind, ew_schema::ConnectionKind::Wire))
            }),
        }
    };
    let own: std::collections::BTreeSet<Id<ew_schema::Function>> =
        q.idx().functions_of_device(device).collect();
    let mut stack: Vec<EndpointKey> = own
        .iter()
        .flat_map(|f| {
            q.idx()
                .connected_cps_of_function(*f)
                .into_iter()
                .map(|(idx, _)| EndpointKey::Cp(*f, idx))
        })
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut reached = false;
    while let Some(at) = stack.pop() {
        if !seen.insert(at) {
            continue;
        }
        for c in q.idx().connections_at(at) {
            let Some(c) = connections.get(c) else { continue };
            if !matches!(
                c.kind,
                ew_schema::ConnectionKind::Wire | ew_schema::ConnectionKind::Core(_)
            ) {
                continue;
            }
            let Some((a, b)) = crate::nets::ends(c) else {
                continue;
            };
            let other = if a == at { b } else { a };
            match other {
                EndpointKey::Cp(f, idx) if !own.contains(&f) => {
                    // A terminal's point on its strip's field side.
                    let field = functions
                        .get(f)
                        .and_then(|f| devices.get(f.device?))
                        .and_then(|t| crate::field_side(q, t.aspects.terminal.as_ref()?.strip))
                        .is_some_and(|side| {
                            q.get::<crate::FunctionCps>(f)
                                .iter()
                                .any(|c| c.idx == idx && c.side.as_ref() == Some(&side))
                        });
                    let core = matches!(c.kind, ew_schema::ConnectionKind::Core(_));
                    if !field && !(core && in_cabinet(f)) {
                        return false;
                    }
                    reached = true;
                }
                _ => stack.push(other),
            }
        }
    }
    reached
}

/// Why Auto-fill rail does not put a device on a rail ([`fill_candidates`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotOnRail {
    /// It has no part yet.
    NoPart,
    /// Its part does not say what it mounts on.
    NotStated(PartRef),
    /// Its part mounts otherwise: screwed, in a cut-out, on a busbar.
    Otherwise(MountKind),
}

/// Why `device` does not go on a rail (`None` for a strip with terminals or a device whose primary part is known to
/// mount on a rail profile): shared by [`fill_candidates`] and `layout.auto_fill`'s default list.
pub fn not_on_rail(q: &Q, device: Id<Device>) -> Option<NotOnRail> {
    let d = q.devices().get(device)?;
    if is_strip_with_terminals(q, d) {
        return None;
    }
    let Some(part) = primary_part(q, d) else {
        return Some(NotOnRail::NoPart);
    };
    match mount_kind_of(q, &part) {
        None => Some(NotOnRail::NotStated(part)),
        Some(kind) if Profile::of(&kind).is_none() => Some(NotOnRail::Otherwise(kind)),
        Some(_) => None,
    }
}

/// The devices Auto-fill rail lists for a rail of the layout space `space` (doc 12 §3.3): the space's [`Unplaced`]
/// devices, then the [`unlocated`] ones, each with why it does not go on a rail (`None` for one that does:
/// [`not_on_rail`]), and whether it seems to stand outside the cabinet ([`stands_outside`]; never one of the space,
/// whose location says where it stands).
pub fn fill_candidates(q: &Q, space: Id<LayoutSpace>) -> Vec<(Id<Device>, Option<NotOnRail>, bool)> {
    let located = q.get::<Unplaced>(space);
    // A device that waits is offered for its primary part: a part use beside its place (a door coupling handle, an added
    // block) is not a fill's.
    located
        .iter()
        .filter(|w| w.device_waits)
        .map(|w| (w.device, false))
        .chain(unlocated(q).into_iter().map(|d| (d, stands_outside(q, d))))
        .map(|(d, outside)| (d, not_on_rail(q, d), outside))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// placement_geometry(p)

/// The value of [`PlacementGeometry`]: a placement's footprint in the frame of its mounting surface.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacementGeom {
    /// The mounting surface whose frame the coordinates are in.
    pub surface: Id<MountingSurface>,
    /// The footprint: the part's `W × H` rectangle at its pose, axis-parallel (a quarter turn swaps `W` and `H`); a
    /// strip's terminals side by side; the unknown 20 × 20 mm square about the pose when [`PlacementGeom::unknown`].
    pub footprint: Rect,
    /// The stored point in the surface frame: the clip point on a rail, the stored origin on a surface.
    pub point: (i128, i128),
    /// The part's turn on the surface: a rail's direction followed by the pose's 0° or 180°, or a surface pose's
    /// `k · 90°`.
    pub turn: Quarter,
    /// The footprint is unknown: the part has no `W` or `H`, the device has no part, or a terminal of the strip
    /// has none; the square is drawn dashed.
    pub unknown: bool,
    /// The part's `front_2d` polylines in the surface frame; empty without them (the footprint is drawn instead,
    /// FR-LAY-011).
    pub outline: Vec<Vec<Pt2>>,
    /// The part the placement stands for ([`realisation`]); `None` for a strip and the device's own place without a
    /// part.
    pub part: Option<PartRef>,
    /// The front is drawn round: the part's `front_shape` is `round` on a square front and it has no `front_2d`
    /// (doc 12 §2.5); the circle is the footprint's inscribed one.
    pub round: bool,
    /// The part's holes (`mech.holes`, in its order) with their centres in the surface frame, as the part is turned
    /// and placed; a centre outside the `Nm` range is left out. Empty for an unknown footprint.
    pub holes: Vec<(Pt2, ew_schema::Hole)>,
}

/// The shape of what a placement realises, in the part frame.
struct Shape {
    /// `(W, H)`; `None`: unknown.
    size: Option<(i128, i128)>,
    /// The clip point in the part frame.
    clip: (i128, i128),
    /// The `front_2d` polylines in the part frame.
    outline: Vec<Vec<Pt2>>,
    part: Option<PartRef>,
    /// The front is round ([`PlacementGeom::round`]).
    round: bool,
    /// The part's holes in the part frame.
    holes: Vec<ew_schema::PartHole>,
}

/// What one item of a strip is ([`StripItem`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StripItemKind {
    /// A terminal of the strip.
    Terminal(Id<Device>),
    /// An accessory standing in the strip (`part_accessories`, per strip: an end plate after the last terminal whose
    /// part names it).
    Accessory(crate::DerivedAccessory),
    /// An accessory a person added to the strip itself: its index in `Strip.accessories`.
    Own(usize),
}

/// One item of a strip in mounting order ([`StripLayout`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StripItem {
    /// What it is.
    pub kind: StripItemKind,
    /// Its part: a terminal's primary part, the accessory's part.
    pub part: Option<PartRef>,
    /// Its width along the strip, `mech.width` in nanometres; `None` when its part has none.
    pub width: Option<i128>,
    /// Its height, `mech.height`; `None` when its part has none.
    pub height: Option<i128>,
    /// Where it starts along the strip, from the strip's start, in nanometres (an item without a width takes none).
    pub s: i128,
}

/// `strip_layout(strip)`: a strip's items in mounting order (doc 12 §2.6, §3.4): its terminals by `seq` and, after
/// each, the accessories a person added to the strip there (`Strip.accessories` by `after_seq`; one before the first
/// terminal stands first), then the accessories its terminals' parts stand there (`part_accessories`, per strip),
/// each with its part's width and its place along the strip. Empty for a missing device and a device without
/// terminals.
#[derive(Debug)]
pub struct StripLayout;

impl Query for StripLayout {
    type Key = Id<Device>;
    type Value = Vec<StripItem>;
    const FAMILY: &'static str = "strip_layout";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<StripItem>> {
        let Some(strip) = q.devices().get(*key).cloned() else {
            return Arc::new(Vec::new());
        };
        let accessories = crate::strip_accessories(q, &strip);
        let size = |part: Option<&PartRef>| {
            let m = part.and_then(|p| mech_of(q, p.copy));
            (
                m.and_then(|m| m.width).map(|w| i128::from(w.0)),
                m.and_then(|m| m.height).map(|h| i128::from(h.0)),
            )
        };
        let mut out: Vec<StripItem> = Vec::new();
        let mut s = 0i128;
        let mut push = |kind: StripItemKind, part: Option<PartRef>| {
            let (width, height) = size(part.as_ref());
            out.push(StripItem {
                kind,
                part,
                width,
                height,
                s,
            });
            s = s.saturating_add(width.unwrap_or(0));
        };
        let terminals = strip_terminals(q, *key);
        if terminals.is_empty() {
            return Arc::new(out);
        }
        // A strip's own accessories by the terminal they follow: the last whose `seq` is not above their `after_seq`.
        // Skip end-bracket entries promoted to `strip_bracket` (`StripAccessory`, `Declared`, or `Stock`) so they are
        // not double-counted inside the strip's own width as well as by `GroupAccessories` (matching `bom.rs`).
        let promoted_bracket_part = crate::strip_bracket(q, &strip)
            .filter(|b| !matches!(b.from, crate::BracketFrom::PartUse(_)))
            .map(|b| b.part.copy);
        let seqs: Vec<u32> = terminals
            .iter()
            .map(|t| t.aspects.terminal.as_ref().map_or(0, |a| a.seq))
            .collect();
        let own: Vec<(usize, Option<usize>, PartRef)> = strip
            .aspects
            .strip
            .as_ref()
            .map(|a| {
                let mut v: Vec<(usize, Option<usize>, PartRef)> = a
                    .accessories
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| {
                        !(promoted_bracket_part == Some(x.part.copy)
                            && crate::accessories::is_strip_end_bracket_accessory(q, x))
                    })
                    .map(|(i, x)| (i, seqs.iter().rposition(|s| *s <= x.after_seq), x.part.clone()))
                    .collect();
                v.sort_by_key(|(i, at, _)| (at.map_or(0, |k| k + 1), *i));
                v
            })
            .unwrap_or_default();
        for (i, _, part) in own.iter().filter(|o| o.1.is_none()) {
            push(StripItemKind::Own(*i), Some(part.clone()));
        }
        for (k, t) in terminals.iter().enumerate() {
            push(StripItemKind::Terminal(t.id), primary_part(q, t));
            for (i, _, part) in own.iter().filter(|o| o.1 == Some(k)) {
                push(StripItemKind::Own(*i), Some(part.clone()));
            }
            for a in accessories.iter().filter(|a| a.after == Some(t.id)) {
                push(StripItemKind::Accessory(a.clone()), Some(a.part.clone()));
            }
        }
        Arc::new(out)
    }
}

/// What a strip takes on its rail as `q` holds it: its terminals and the accessories standing in it (an end plate, a
/// partition) side by side, `(width, height)` with the terminals' largest height; `None` when a terminal has no width or
/// height. The one reckoning of a strip's footprint: its placement's shape, and the commands that push the items after
/// a strip or a device that grows ([`rail_extent`]).
pub fn strip_size(q: &Q, strip: Id<Device>) -> Option<(i128, i128)> {
    let mut width = 0i128;
    let mut height = 0i128;
    let mut known = true;
    for item in q.get::<StripLayout>(strip).iter() {
        match (&item.kind, item.width, item.height) {
            (StripItemKind::Terminal(_), Some(w), Some(h)) => {
                width += w;
                height = height.max(h);
            }
            (StripItemKind::Terminal(_), _, _) => known = false,
            (StripItemKind::Accessory(_) | StripItemKind::Own(_), w, _) => width += w.unwrap_or(0),
        }
    }
    known.then_some((width, height))
}

/// The shape of a placement standing for `part` ([`realisation`]): a strip's items side by side ([`StripLayout`]: the
/// terminals and the accessories standing in it, widths summed, the terminals' largest height, the clip point at the
/// left end at mid-height; unknown when a terminal has no width or height), else the part's `W × H` with its clip point
/// (`rail_offset`, else the centre); unknown without a part.
fn shape(q: &Q, device: &Device, part: Option<&PartRef>) -> Shape {
    if part.is_none() && is_strip_with_terminals(q, device) {
        let size = strip_size(q, device.id);
        return Shape {
            size,
            clip: size.map_or((0, 0), |(_, h)| (0, h / 2)),
            outline: Vec::new(),
            part: None,
            round: false,
            holes: Vec::new(),
        };
    }
    let part = part.cloned();
    let mech = part.as_ref().and_then(|p| mech_of(q, p.copy));
    let size = mech.and_then(|m| Some((i128::from(m.width?.0), i128::from(m.height?.0))));
    Shape {
        size,
        clip: if size.is_some() { clip_offset(mech) } else { (0, 0) },
        outline: if size.is_some() {
            mech.map(|m| m.front_2d.clone()).unwrap_or_default()
        } else {
            Vec::new()
        },
        round: mech.is_some_and(|m| m.front_2d.is_empty() && m.front_is_round()),
        holes: if size.is_some() {
            mech.map(|m| m.holes.clone()).unwrap_or_default()
        } else {
            Vec::new()
        },
        part,
    }
}

/// A point of i128 coordinates as a `Pt2`, `None` outside the `Nm` range.
fn pt(u: i128, v: i128) -> Option<Pt2> {
    Some(Pt2::new(Nm(i64::try_from(u).ok()?), Nm(i64::try_from(v).ok()?)))
}

/// `placement_geometry(p)`: the footprint and outline of a placement in its surface's frame, and whether it is
/// unknown (doc 12 §2.6).
///
/// On a rail the pose is `t = (s, 0, 0)`: the part's clip point lies on the rail axis at `s` from `path[0]`, and the
/// part turns by the rail's direction followed by the pose's 0° or 180°; the part origin is the clip point minus the
/// clip offset turned by that turn. On the surface the pose `t = (u, v, 0)` is the part origin, turned by `k · 90°`
/// about it. The part is the one the placement stands for ([`realisation`]). The footprint is the part's `W × H`
/// rectangle from its origin, turned; an unknown footprint (no part, a part without a size) is the 20 × 20 mm square
/// centred on the pose's point (the clip point on a rail, `(u, v)` on the surface).
///
/// `None` for a missing placement or device, a carrier that is not a rail with a valid axis (a duct carries none), a
/// missing surface, a turn that is not a quarter turn, or a footprint coordinate outside the `Nm` range (an outline
/// point outside it drops the outline only, [`PlacementGeom::outline`] empty). A rail pose with `s`
/// outside `[0, L]` or `t.y`, `t.z` other than 0 still gets its footprint (from `t.x`): EW-LAY-010 reports it.
#[derive(Debug)]
pub struct PlacementGeometry;

impl Query for PlacementGeometry {
    type Key = Id<Placement>;
    type Value = Option<PlacementGeom>;
    const FAMILY: &'static str = "placement_geometry";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<PlacementGeom>> {
        Arc::new(placement_geom(q, *key))
    }
}

/// The `front_2d` polylines placed by `place`; empty (no outline) when any point falls outside the `Nm` range, so the
/// footprint and the occupancy stay (part 4, finding 4).
fn placed_outline(lines: &[Vec<Pt2>], place: impl Fn((i128, i128)) -> Option<Pt2>) -> Vec<Vec<Pt2>> {
    lines
        .iter()
        .map(|line| {
            line.iter()
                .map(|p| place((i128::from(p.x.0), i128::from(p.y.0))))
                .collect::<Option<Vec<Pt2>>>()
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn placement_geom(q: &Q, key: Id<Placement>) -> Option<PlacementGeom> {
    let pl = q.table::<Placement>().get(key)?.clone();
    let device = q.devices().get(pl.device)?.clone();
    let pose_turn = Quarter::of(pl.pose.q)?;
    let (surface, turn, anchor, on_rail) = match pl.carrier {
        CarrierRef::Carrier(c) => {
            let carrier = q.table::<Carrier>().get(c)?;
            if carrier.kind != CarrierKind::Rail {
                return None;
            }
            let axis = RailAxis::of(&carrier.path)?;
            (
                carrier.surface,
                axis.dir.then(pose_turn),
                axis.point_at(i128::from(pl.pose.t[0].0)),
                true,
            )
        }
        CarrierRef::Surface(s) => {
            if !q.table::<MountingSurface>().contains(s) {
                return None;
            }
            let [u, v, _] = pl.pose.t;
            (s, pose_turn, (i128::from(u.0), i128::from(v.0)), false)
        }
        CarrierRef::Unknown(_) => return None,
    };
    let shape = shape(q, &device, realisation(q, &device, &pl).part.as_ref());
    let Some((w, h)) = shape.size else {
        let half = i128::from(UNKNOWN_SIDE / 2);
        let footprint = Rect::from_points(
            pt(anchor.0 - half, anchor.1 - half)?,
            pt(anchor.0 + half, anchor.1 + half)?,
        );
        return Some(PlacementGeom {
            surface,
            footprint,
            point: anchor,
            turn,
            unknown: true,
            outline: Vec::new(),
            part: shape.part,
            round: false,
            holes: Vec::new(),
        });
    };
    let origin = if on_rail {
        let (cu, cv) = turn.rotate(shape.clip);
        (anchor.0 - cu, anchor.1 - cv)
    } else {
        anchor
    };
    let place = |(x, y): (i128, i128)| {
        let (du, dv) = turn.rotate((x, y));
        pt(origin.0 + du, origin.1 + dv)
    };
    let footprint = Rect::from_points(place((0, 0))?, place((w, h))?);
    let outline = placed_outline(&shape.outline, place);
    let holes = shape
        .holes
        .iter()
        .filter_map(|h| Some((place((i128::from(h.x.0), i128::from(h.y.0)))?, h.hole.clone())))
        .collect();
    Some(PlacementGeom {
        surface,
        footprint,
        point: anchor,
        turn,
        unknown: false,
        outline,
        part: shape.part,
        round: shape.round,
        holes,
    })
}

/// The clearance pads along a rail of a placement realising `part`: `[clearance.left,
/// clearance.right]`, swapped when `flipped`; `[0, 0]` without a part (a strip, a partless device) or a clearance; a
/// negative side counts as 0.
fn pads(q: &Q, part: Option<&PartRef>, flipped: bool) -> [i128; 2] {
    let Some(c) = part
        .and_then(|p| mech_of(q, p.copy))
        .and_then(|m| m.clearance.as_ref())
    else {
        return [0, 0];
    };
    let (left, right) = (i128::from(c.left.0).max(0), i128::from(c.right.0).max(0));
    if flipped { [right, left] } else { [left, right] }
}

/// What a placement of a device takes along a rail: the width of its footprint along the axis, where its
/// clip point lies from the footprint's left (smaller-`s`) edge, its clearance pads and whether it is a strip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RailExtent {
    /// The footprint's extent along the axis, in nanometres (the unknown square's side when unknown).
    pub width: i128,
    /// The clip point's distance from the footprint's left edge along the axis: `s0 = s_clip − clip`.
    pub clip: i128,
    /// The clearance pads `[before, after]` along the axis ([`Occupied::pad`]).
    pub pad: [i128; 2],
    /// Whether the placement places a strip with terminals as a whole (no part, D8 case 3).
    pub strip: bool,
}

/// `rail_extent`: what a placement of `device` standing for `part` (a placement's [`realisation`], or what placing the
/// device places; `None`: the strip as a whole, else the unknown size), turned 0° (`flipped` false) or 180° on a rail,
/// takes along the axis: the shape [`PlacementGeometry`] places, so a placement at clip point `s` occupies
/// `[s − clip, s − clip + width]` in [`RailOccupancy`].
pub fn rail_extent(q: &Q, device: &Device, part: Option<&PartRef>, flipped: bool) -> RailExtent {
    let strip = places_strip(q, device, part);
    let shape = shape(q, device, part);
    let pad = if strip {
        [0, 0]
    } else {
        pads(q, shape.part.as_ref(), flipped)
    };
    match shape.size {
        Some((w, _)) => RailExtent {
            width: w,
            clip: if flipped { w - shape.clip.0 } else { shape.clip.0 },
            pad,
            strip,
        },
        None => RailExtent {
            width: i128::from(UNKNOWN_SIDE),
            clip: i128::from(UNKNOWN_SIDE / 2),
            pad,
            strip,
        },
    }
}

/// Whether a placement of `device` with the stored part use `part` places a strip with terminals as a whole (D8 case
/// 3): no part, and the device is a strip with terminals.
pub fn places_strip(q: &Q, device: &Device, part: Option<&PartRef>) -> bool {
    part.is_none() && is_strip_with_terminals(q, device)
}

// ---------------------------------------------------------------------------------------------------------
// rail_occupancy(carrier)

/// One occupied interval of a rail: a placement's footprint projected onto the rail axis.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Occupied {
    /// Where the footprint starts along the axis, from `path[0]`, in nanometres.
    pub s0: i128,
    /// Where it ends, `s1 ≥ s0`.
    pub s1: i128,
    /// The placement.
    pub placement: Id<Placement>,
    /// Its device.
    pub device: Id<Device>,
    /// Whether the placement is locked (excluded from push, swap and auto-fill).
    pub locked: bool,
    /// Whether its footprint is unknown.
    pub unknown: bool,
    /// The clearance pads along the rail axis, `[before, after]` in nanometres: the realised part's
    /// `clearance.left` and `clearance.right`, swapped when the placement is flipped (turned 180° on the rail); `[0, 0]`
    /// for a strip, a device without a part and a part without a clearance; a negative clearance counts as 0. The pads
    /// space the snapping only: EW-LAY-006 compares the bare intervals `[s0, s1]`. Last, so that the derived order
    /// stays `(s0, s1, placement, …)`.
    pub pad: [i128; 2],
}

/// `rail_occupancy(carrier)`: the intervals the placements on a rail occupy along its axis, sorted by `(s0, s1,
/// placement)` (doc 12 §2.6). Strips are one interval (their terminals side by side). Intervals may overlap: the
/// overlap is reported (EW-LAY-006), never resolved. Empty for a missing carrier, a duct, a rail without a valid
/// axis; a placement without geometry is left out. The intervals are the bare footprints; each carries its clearance
/// pads ([`Occupied::pad`]), which the snapping reads and the overlap check does not.
#[derive(Debug)]
pub struct RailOccupancy;

impl Query for RailOccupancy {
    type Key = Id<Carrier>;
    type Value = Vec<Occupied>;
    const FAMILY: &'static str = "rail_occupancy";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<Occupied>> {
        let Some(carrier) = q.table::<Carrier>().get(*key).cloned() else {
            return Arc::new(Vec::new());
        };
        let Some(axis) = (carrier.kind == CarrierKind::Rail)
            .then(|| RailAxis::of(&carrier.path))
            .flatten()
        else {
            return Arc::new(Vec::new());
        };
        let (du, dv) = axis.dir.rotate((1, 0));
        let (su, sv) = (i128::from(axis.start.x.0), i128::from(axis.start.y.0));
        let along = |p: Pt2| (i128::from(p.x.0) - su) * du + (i128::from(p.y.0) - sv) * dv;
        let placements = q.table::<Placement>();
        let mut out: Vec<Occupied> = q
            .idx()
            .placements_by_carrier(*key)
            .filter_map(|p| {
                let geom = q.get::<PlacementGeometry>(p);
                let geom = geom.as_ref().as_ref()?;
                let pl = placements.get(p)?;
                let (a, b) = (along(geom.footprint.min()), along(geom.footprint.max()));
                let flipped = Quarter::of(pl.pose.q) == Some(Quarter::HALF);
                Some(Occupied {
                    s0: a.min(b),
                    s1: a.max(b),
                    placement: p,
                    device: pl.device,
                    locked: pl.locked,
                    unknown: geom.unknown,
                    pad: pads(q, geom.part.as_ref(), flipped),
                })
            })
            .collect();
        out.sort();
        Arc::new(out)
    }
}

// ---------------------------------------------------------------------------------------------------------
// layout_label(p)

/// How a layout view labels its placements (FR-LAY-009; the `label_mode` of a surface view).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum LabelMode {
    /// The displayed tag on the view's page: identifier suppression against the page's structure ("-X1031").
    #[default]
    Abbreviated,
    /// The full designation ("=P01+J-E-2416-X1031").
    Full,
}

/// `layout_label((placement, page, mode))`: the label text of a placement on a layout page (D10's text, doc 12 §5.3):
/// the device's displayed tag on the page (abbreviated; frozen tags print as frozen, "T55") or its full designation
/// (full, the page is not read). A layout page without a location of its own suppresses the location of the layout
/// space its surface view shows (the cabinet the page draws), so "+CAB1-K1" prints "-K1" on that cabinet's layout. The text is derived from the device's tag each time, so renumbering a device changes
/// its label and no layout record (D-02). A placement of one function prints its device's label: functions carry no
/// designation member in format 0.1, so D10's ":" suffix has nothing to add yet. Empty for a missing placement, device
/// or page (the full label reads the page too, so that a deleted page's labels leave the memo store with it).
#[derive(Debug)]
pub struct LayoutLabel;

impl Query for LayoutLabel {
    type Key = (Id<Placement>, Id<Page>, LabelMode);
    type Value = String;
    const FAMILY: &'static str = "layout_label";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<String> {
        let (placement, page, mode) = *key;
        let Some(device) = q.table::<Placement>().get(placement).map(|p| p.device) else {
            return Arc::new(String::new());
        };
        if q.pages().get(page).is_none() {
            return Arc::new(String::new());
        }
        match mode {
            LabelMode::Abbreviated => {
                let tag = q.get::<DeviceTag>(device);
                let Some(tag) = tag.as_ref() else {
                    return Arc::new(String::new());
                };
                Arc::new(tag.displayed(&q.get::<PageDisplayStructure>(page)))
            }
            LabelMode::Full => {
                let tag = q.get::<DeviceTag>(device);
                Arc::new(tag.as_ref().as_ref().map(|t| t.full.clone()).unwrap_or_default())
            }
        }
    }
}

/// The location node of the layout space whose surface the panel-layout page `page` shows.
pub(crate) fn shown_location(q: &Q, page: Id<Page>) -> Option<Id<StructureNode>> {
    let surface = super::legend::page_surface(q, page)?;
    let enclosure = q.table::<MountingSurface>().get(surface)?.enclosure;
    let space = q.table::<Enclosure>().get(enclosure)?.space;
    Some(q.table::<LayoutSpace>().get(space)?.location)
}

// ---------------------------------------------------------------------------------------------------------
// carrier_geometry(carrier)

/// The value of [`CarrierGeometry`]: a carrier's geometry in its surface's frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CarrierGeom {
    /// The mounting surface.
    pub surface: Id<MountingSurface>,
    /// The carrier's kind.
    pub kind: CarrierKind,
    /// Why the path is invalid, if it is; the length and outline are then not derived.
    pub path_error: Option<PathError>,
    /// The path length in nanometres (the BOM quantity of part 4); `None` for an invalid path or a kind this
    /// build does not know.
    pub length: Option<i128>,
    /// A rail's axis.
    pub axis: Option<RailAxis>,
    /// The outline: per path segment, the rectangle of the carrier's width centred on the segment (a duct's `width`, a
    /// rail's profile width: 35 mm for TS 35, 32 mm, 15 mm); duct segments butt-joint at 90° corners and T-junctions
    /// on the surface (vertical segments extend to the outer edge of meeting horizontal ducts; horizontal segments
    /// retract flush to the vertical duct's side wall). Empty when the width or path is unknown.
    pub outline: Vec<Rect>,
    /// The straight pieces it is cut into, each from its start to its end on the axis or the centreline, in the path's
    /// direction: a duct's as its butt joints cut it, a rail's path. What its fixing holes are spaced on.
    pub pieces: Vec<[Pt2; 2]>,
}

/// One axis-parallel segment of a valid duct in surface coordinates (i128 nanometres).
#[derive(Clone, Copy)]
struct DuctSeg {
    horizontal: bool,
    /// Whether the path runs from `hi` to `lo`.
    back: bool,
    fixed: i128,
    lo: i128,
    hi: i128,
    half: i128,
}

impl DuctSeg {
    fn of_carrier(c: &Carrier) -> Vec<DuctSeg> {
        if c.kind != CarrierKind::Duct || check_path(&c.kind, &c.path).is_err() {
            return Vec::new();
        }
        let CarrierParams::Duct(d) = &c.params else {
            return Vec::new();
        };
        let half = i128::from(d.width.0) / 2;
        c.path
            .windows(2)
            .map(|s| {
                let (ax, ay, bx, by) = (
                    i128::from(s[0].x.0),
                    i128::from(s[0].y.0),
                    i128::from(s[1].x.0),
                    i128::from(s[1].y.0),
                );
                if ay == by {
                    DuctSeg {
                        horizontal: true,
                        back: bx < ax,
                        fixed: ay,
                        lo: ax.min(bx),
                        hi: ax.max(bx),
                        half,
                    }
                } else {
                    DuctSeg {
                        horizontal: false,
                        back: by < ay,
                        fixed: ax,
                        lo: ay.min(by),
                        hi: ay.max(by),
                        half,
                    }
                }
            })
            .collect()
    }
}

/// Computes the butt-jointed outline rectangles, the total cut length and the pieces ([`CarrierGeom::pieces`]) of a
/// valid duct `c` among all valid ducts on `c.surface`. Vertical segments are continuous across 4-way through-crossings
/// and extend across corners to the outer edge of meeting horizontal ducts (even when drawn to the near wall rather
/// than the centreline). Horizontal segments retract flush against vertical ducts' side walls and split across 4-way
/// through-crossings; a vertical branch ending on a continuous horizontal duct stops flush against that horizontal
/// duct's wall.
fn duct_butt_geometry(q: &Q, c: &Carrier) -> (Vec<Rect>, i128, Vec<[Pt2; 2]>) {
    let segs = DuctSeg::of_carrier(c);
    let carriers = q.table::<Carrier>();
    let mut all_segs: Vec<DuctSeg> = Vec::new();
    for cid in q.idx().carriers_of_surface(c.surface) {
        if let Some(other) = carriers.get(cid) {
            all_segs.extend(DuctSeg::of_carrier(other));
        }
    }
    let mut rects = Vec::with_capacity(segs.len());
    let mut pieces = Vec::with_capacity(segs.len());
    let mut length = 0i128;
    for seg in segs {
        if seg.horizontal {
            let (mut new_lo, mut new_hi) = (seg.lo, seg.hi);
            for v in all_segs.iter().filter(|o| !o.horizontal) {
                let meets_y = v.lo <= seg.fixed + seg.half && seg.fixed - seg.half <= v.hi;
                if !meets_y {
                    continue;
                }
                if seg.lo >= v.fixed - v.half && seg.lo <= v.fixed + v.half && seg.hi > v.fixed {
                    new_lo = new_lo.max(v.fixed + v.half);
                }
                if seg.hi >= v.fixed - v.half && seg.hi <= v.fixed + v.half && seg.lo < v.fixed {
                    new_hi = new_hi.min(v.fixed - v.half);
                }
            }
            if new_lo >= new_hi {
                continue;
            }
            // Split across any vertical duct that crosses right through this horizontal segment (4-way crossing).
            let mut spans = vec![(new_lo, new_hi)];
            for v in all_segs.iter().filter(|o| !o.horizontal) {
                let crosses_y = v.lo < seg.fixed - seg.half && seg.fixed + seg.half < v.hi;
                if !crosses_y {
                    continue;
                }
                let (cut_lo, cut_hi) = (v.fixed - v.half, v.fixed + v.half);
                let mut next = Vec::with_capacity(spans.len() + 1);
                for (a, b) in spans {
                    if a < cut_lo && b > cut_hi {
                        next.push((a, cut_lo));
                        next.push((cut_hi, b));
                    } else {
                        next.push((a, b));
                    }
                }
                spans = next;
            }
            let mut along = Vec::with_capacity(spans.len());
            for (a, b) in spans {
                if a >= b {
                    continue;
                }
                length = length.saturating_add(b - a);
                let Some(rect) = pt(a, seg.fixed - seg.half)
                    .and_then(|p0| pt(b, seg.fixed + seg.half).map(|p1| Rect::from_points(p0, p1)))
                else {
                    return (Vec::new(), length, Vec::new());
                };
                rects.push(rect);
                along.extend(pt(a, seg.fixed).zip(pt(b, seg.fixed)));
            }
            if seg.back {
                along.reverse();
            }
            pieces.extend(
                along
                    .into_iter()
                    .map(|(a, b)| if seg.back { [b, a] } else { [a, b] }),
            );
        } else {
            let (mut new_lo, mut new_hi) = (seg.lo, seg.hi);
            for h in all_segs.iter().filter(|o| o.horizontal) {
                let h_spans_across = h.lo < seg.fixed - seg.half && seg.fixed + seg.half < h.hi;
                let meets_x = if h_spans_across {
                    true
                } else {
                    h.lo <= seg.fixed + seg.half && seg.fixed - seg.half <= h.hi
                };
                if !meets_x {
                    continue;
                }
                if h_spans_across {
                    if seg.lo >= h.fixed - h.half && seg.lo <= h.fixed + h.half && seg.hi > h.fixed {
                        new_lo = new_lo.max(h.fixed + h.half);
                    }
                    if seg.hi >= h.fixed - h.half && seg.hi <= h.fixed + h.half && seg.lo < h.fixed {
                        new_hi = new_hi.min(h.fixed - h.half);
                    }
                } else {
                    if seg.lo >= h.fixed - h.half && seg.lo <= h.fixed + h.half && seg.hi > h.fixed {
                        new_lo = new_lo.min(h.fixed - h.half);
                    }
                    if seg.hi >= h.fixed - h.half && seg.hi <= h.fixed + h.half && seg.lo < h.fixed {
                        new_hi = new_hi.max(h.fixed + h.half);
                    }
                }
            }
            if new_lo >= new_hi {
                continue;
            }
            length = length.saturating_add(new_hi - new_lo);
            let Some(rect) = pt(seg.fixed - seg.half, new_lo)
                .and_then(|p0| pt(seg.fixed + seg.half, new_hi).map(|p1| Rect::from_points(p0, p1)))
            else {
                return (Vec::new(), length, Vec::new());
            };
            rects.push(rect);
            pieces.extend(
                (pt(seg.fixed, new_lo).zip(pt(seg.fixed, new_hi)))
                    .map(|(a, b)| if seg.back { [b, a] } else { [a, b] }),
            );
        }
    }
    (rects, length, pieces)
}

/// `carrier_geometry(carrier)`: the axis check, length, rail axis and outline of a carrier (doc 12 §2.4). `None`
/// for a missing carrier.
#[derive(Debug)]
pub struct CarrierGeometry;

impl Query for CarrierGeometry {
    type Key = Id<Carrier>;
    type Value = Option<CarrierGeom>;
    const FAMILY: &'static str = "carrier_geometry";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<CarrierGeom>> {
        let Some(c) = q.table::<Carrier>().get(*key).cloned() else {
            return Arc::new(None);
        };
        let known = matches!(c.kind, CarrierKind::Rail | CarrierKind::Duct);
        let path_error = check_path(&c.kind, &c.path).err();
        let valid = known && path_error.is_none();
        let width = match (&c.kind, &c.params) {
            (CarrierKind::Duct, CarrierParams::Duct(d)) => Some(i128::from(d.width.0)),
            (CarrierKind::Rail, CarrierParams::Rail(r)) => Profile::of(&r.profile).map(Profile::width),
            _ => None,
        };
        let path = || c.path.windows(2).map(|s| [s[0], s[1]]).collect::<Vec<_>>();
        let (outline, length, pieces) = match width.filter(|_| valid) {
            Some(_) if c.kind == CarrierKind::Duct => {
                let (outline, len, pieces) = duct_butt_geometry(q, &c);
                (outline, Some(len), pieces)
            }
            Some(w) => {
                let outline = c
                    .path
                    .windows(2)
                    .map(|s| {
                        let (a, b) = (s[0], s[1]);
                        let half = w / 2;
                        let (ax, ay, bx, by) = (
                            i128::from(a.x.0),
                            i128::from(a.y.0),
                            i128::from(b.x.0),
                            i128::from(b.y.0),
                        );
                        if ay == by {
                            Some(Rect::from_points(pt(ax, ay - half)?, pt(bx, by + half)?))
                        } else {
                            Some(Rect::from_points(pt(ax - half, ay)?, pt(bx + half, by)?))
                        }
                    })
                    .collect::<Option<Vec<_>>>()
                    .unwrap_or_default();
                (outline, Some(path_length(&c.path)), path())
            }
            None => (Vec::new(), valid.then(|| path_length(&c.path)), path()),
        };
        Arc::new(Some(CarrierGeom {
            surface: c.surface,
            kind: c.kind.clone(),
            path_error,
            length,
            axis: (c.kind == CarrierKind::Rail)
                .then(|| RailAxis::of(&c.path))
                .flatten(),
            outline,
            pieces,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outline point that lands outside the `Nm` range drops the outline (an
    /// empty one), never the placement's geometry; points in range are placed.
    #[test]
    fn an_outline_point_outside_the_nm_range_drops_only_the_outline() {
        let p = |x: i64, y: i64| Pt2::new(Nm(x), Nm(y));
        let lines = vec![vec![p(0, 0), p(5, 0)], vec![p(0, 0), p(20, 0)]];
        // Near the top of the range: the second line's (20, 0) overflows.
        let far = |(x, y): (i128, i128)| pt(i128::from(i64::MAX) - 10 + x, y);
        assert_eq!(placed_outline(&lines, far), Vec::<Vec<Pt2>>::new());
        let near = |(x, y): (i128, i128)| pt(100 + x, y);
        assert_eq!(
            placed_outline(&lines, near),
            vec![vec![p(100, 0), p(105, 0)], vec![p(100, 0), p(120, 0)]]
        );
    }
}
