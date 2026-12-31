// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What fits a device (doc 07 §4.3 "What fits", FR-PRT-015, FR-DEV-033): [`fit_report`] judges a part for a device by
//! the pins and clamps the device has wired, and says too whether a wired clamp has no size given; the part dialog
//! (`ew-api`'s `part_offers`) asks it for every offer and words the first reason found. Whether the part's function is
//! the device's is the caller's (it ranks the offers by it already) and comes in as `function_fits`. Nothing is stored.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::natural_key;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ContactKind, CpData, Csa, Device, Enclosure, FnDef, FnRole, Function, LibRef,
    MountingSurface, Part, PartKind, SurfaceKind, TemplateFn, template_entry_of_function,
};
use ew_units::Dec3;

use crate::Q;
use crate::cps::FunctionCps;
use crate::part_lay;
use crate::part_pins::{
    Former, OwnFunction, TakenPiece, formers, own_function, part_pins, pieces_after, pin_names, stands_after,
};
use crate::potentials::PotentialPartition;
use crate::wire_props::WirePropsOf;

/// One wired contact or pin that stands in the way of a part ([`Misfit::Many`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ContactMisfit {
    /// The part has no free contact of the same kind for a wired contact of the device.
    Contact {
        /// The pins the contact prints (`21-22`).
        pins: String,
    },
    /// The part has no pin of the designation `pin`, which the device has wired.
    MissingPin {
        /// The designation as the device prints it.
        pin: String,
    },
    /// The part has the pin `pin` the device has wired, but on a contact of another kind than the wired one.
    PinOnOtherContact {
        /// The designation as the device prints it.
        pin: String,
        /// The pins the wired contact prints (`31-32`).
        pins: String,
        /// The kind of the wired contact.
        is: ContactKind,
        /// The kind of the part's contact that has the pin.
        on: ContactKind,
    },
}

impl ContactMisfit {
    fn sort_key(&self) -> &str {
        match self {
            ContactMisfit::Contact { pins } | ContactMisfit::PinOnOtherContact { pins, .. } => pins,
            ContactMisfit::MissingPin { pin } => pin,
        }
    }

    fn into_misfit(self) -> Misfit {
        match self {
            ContactMisfit::Contact { pins } => Misfit::Contact { pins },
            ContactMisfit::MissingPin { pin } => Misfit::MissingPin { pin },
            ContactMisfit::PinOnOtherContact { pin, pins, is, on } => {
                Misfit::PinOnOtherContact { pin, pins, is, on }
            }
        }
    }
}

/// Why a part does not fit a device: the first reason found, in this order (with every blocking wired contact or pin
/// collected into [`Misfit::Many`] when more than one stands in the way).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Misfit {
    /// A part of another kind: no template function the device's main function can become.
    Function {
        /// The FnDef of the part's main template function (its first `main` entry, else its first), whose kind the
        /// sentence names beside the device's; `None` for a part without a template.
        part: Option<LibRef>,
    },
    /// The part has no free contact of the same kind for a wired contact of the device.
    Contact {
        /// The pins the contact prints (`21-22`).
        pins: String,
    },
    /// The part has no pin of the designation `pin`, which the device has wired.
    MissingPin {
        /// The designation as the device prints it.
        pin: String,
    },
    /// The part has the pin `pin` the device has wired, but on a contact of another kind than the wired one.
    PinOnOtherContact {
        /// The designation as the device prints it.
        pin: String,
        /// The pins the wired contact prints (`31-32`).
        pins: String,
        /// The kind of the wired contact.
        is: ContactKind,
        /// The kind of the part's contact that has the pin.
        on: ContactKind,
    },
    /// More than one wired contact or pin of the device stands in the way, in natural pin order.
    Many(Vec<ContactMisfit>),
    /// The clamp `pin` takes `takes` (mm²); the wire `wire` on it is `csa`, compared by its area.
    ClampTooSmall {
        /// The clamp's designation.
        pin: String,
        /// The cross-sections it takes, smallest and largest, in mm².
        takes: (Dec3, Dec3),
        /// The wire that does not fit (its carrier connection).
        wire: Id<Connection>,
        /// The wire's effective cross-section as given (mm², AWG or kcmil).
        csa: Csa,
    },
}

/// The pin of a part a connection point of a device is, once the part stands there.
enum Judged<'p> {
    /// That pin.
    Pin(&'p CpData),
    /// A point of a piece that names no pins, which prints its function's names: nothing to judge.
    Unnamed,
    /// The part has no such pin.
    Missing,
}

/// The piece of a part per function of a device.
type Pieces = BTreeMap<Id<Function>, Option<TakenPiece>>;

/// The functions of `device` of the part use `group` (`None`: its own part's) as `part` would find them in that use's
/// place, and those for which `part` has no contact of their kind: one that had a piece of the part it replaces, or
/// any other but a bare box. One that had a piece stands in the piece [`pieces_after`] gives it, a pin found there by
/// the name the old part gave it, so that a rename on the device never blocks; any other takes what [`part_pins`] gives
/// it, the pieces of the others being theirs.
fn pieces_of(
    q: &Q,
    device: &Device,
    group: Option<u16>,
    functions: &[Id<Function>],
    part: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> (Pieces, BTreeSet<Id<Function>>) {
    let names = |f: &Function, t: &TemplateFn| {
        ew_ids::v5::lib_copy_id::<FnDef>(t.fndef.library.as_uuid(), t.fndef.item.as_uuid()) == f.def
    };
    let rows: Vec<(Id<Function>, &Function)> = (functions.iter())
        .filter_map(|f| Some((*f, &**q.functions().get(*f)?)))
        .collect();
    let parts = q.parts();
    let uses =
        (device.parts.iter()).filter_map(|u| parts.get(u.part.copy).map(|p| (u.part.copy, u.added, &p.item)));
    // The piece each follows now, of whichever part of the device.
    let follows: BTreeMap<Id<Function>, (Id<Part>, usize)> = (rows.iter())
        .filter_map(|(id, f)| {
            let (copy, _, n) =
                template_entry_of_function(uses.clone(), f.added, f.template_entry, |t| names(f, t))?;
            Some((*id, (copy, n)))
        })
        .collect();
    let old = (device.parts.iter())
        .find(|u| u.added == group)
        .map(|u| u.part.copy);
    let mut out = BTreeMap::new();
    let mut gone = BTreeSet::new();
    let mut takes: BTreeMap<Id<Function>, usize> = BTreeMap::new();
    let mut had: Vec<Former> = Vec::new();
    if let Some(was) = old.and_then(|copy| parts.get(copy)) {
        had = formers(q, device.id, group, was.id);
        // A bare box pairs its pins by name through `part_pins`.
        had.retain(|f| functions.contains(&f.f) && !f.own.def.cps.is_empty());
        let version = part_lay::is_version_of(was, part);
        let now = pieces_after(&had, &was.item, part, version, def_of);
        for (f, n) in had.iter().zip(now) {
            match n {
                Some(n) => {
                    takes.insert(f.f, n);
                    out.insert(f.f, Some(stands_after(f, part, n, def_of)));
                }
                None => {
                    gone.insert(f.f);
                }
            }
        }
    }
    let had: BTreeSet<Id<Function>> = had.into_iter().map(|f| f.f).collect();
    // Where none had a piece, one that names an entry of the part keeps it. A bare box pairs its pins by name.
    if had.is_empty() {
        let template = &part.function_template;
        takes = ew_model::piece_owners(rows.iter().filter_map(|(id, f)| {
            if q.fndefs().get(f.def).is_some_and(|d| d.item.cps.is_empty()) {
                return None;
            }
            let n = f.template_entry.map(usize::from)?;
            template
                .get(n)
                .is_some_and(|t| names(f, t))
                .then_some((*id, n, *f))
        }));
    }
    // One that follows another part of the device stays with it.
    let elsewhere = |id: &Id<Function>| follows.get(id).is_some_and(|(copy, _)| Some(*copy) != old);
    let own: Vec<(Id<Function>, OwnFunction)> = (functions.iter())
        .filter(|f| !elsewhere(f) && !gone.contains(f))
        .filter_map(|f| Some((*f, own_function(q, *f, takes.get(f).copied())?)))
        .collect();
    let (ids, own): (Vec<_>, Vec<_>) = own.into_iter().unzip();
    let paired = part_pins(&own, part, def_of);
    for ((f, own), piece) in ids.into_iter().zip(&own).zip(paired) {
        if had.contains(&f) {
            continue;
        }
        // No piece of its kind is left for it. A bare box has no kind to ask: its pins go by name alone.
        if piece.is_none() && !own.def.cps.is_empty() {
            gone.insert(f);
        }
        out.insert(f, piece);
    }
    (out, gone)
}

/// The pin of `part` that connection point `cp` of function `f` is, `piece` being what [`pieces_of`] says of `f`.
fn judged<'p>(
    q: &Q,
    (f, cp): (Id<Function>, &crate::Cp),
    part: &'p Part,
    piece: Option<&Option<TakenPiece>>,
) -> Judged<'p> {
    let at = |pin: Option<u16>| match pin {
        Some(pin) => (part.cp_pattern.iter().find(|d| d.idx == pin)).map_or(Judged::Missing, Judged::Pin),
        None => Judged::Unnamed,
    };
    if let Some(to) = piece.and_then(Option::as_ref).and_then(|t| t.pin(cp.idx)) {
        return to.map_or(Judged::Missing, |(_, pin)| at(pin));
    }
    let name = pin_names(q, f, cp.idx)
        .into_iter()
        .next()
        .unwrap_or_else(|| cp.designation.clone());
    let key = natural_key(&name);
    if let Some(named) = (part.cp_pattern.iter()).find(|d| natural_key(d.designation.as_str()) == key) {
        return Judged::Pin(named);
    }
    // A name no part gave: the point stands where the part draws its function.
    if cp.pin.is_none()
        && let Some(func) = q.functions().get(f)
        && let Some(def) = q.fndefs().get(func.def)
        && let Some(n) = (part.function_template.iter()).position(|t| {
            ew_ids::v5::lib_copy_id::<FnDef>(t.fndef.library.as_uuid(), t.fndef.item.as_uuid()) == func.def
        })
        && let Some(end) = (part_lay::ends(part, n, Some(&def.item)).iter()).find(|e| e.idx == cp.idx)
    {
        return at(end.pin);
    }
    Judged::Missing
}

/// What a device's records make it, which narrows the parts it takes as its own (doc 12 §3.1), where a function would
/// say what fits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MadeOf {
    /// A valve terminal's blanking plate.
    BlankingPlate,
    /// The device a cabinet names.
    Enclosure,
    /// The device a plate surface names.
    MountingPlate,
    /// A cable.
    Cable,
}

fn made_of(q: &Q, device: Id<Device>) -> Option<MadeOf> {
    if crate::is_blanking_plate(q, device) {
        Some(MadeOf::BlankingPlate)
    } else if q.table::<Enclosure>().iter().any(|(_, e)| e.device == device) {
        Some(MadeOf::Enclosure)
    } else if (q.table::<MountingSurface>().iter())
        .any(|(_, s)| s.kind == SurfaceKind::Plate && s.device == Some(device))
    {
        Some(MadeOf::MountingPlate)
    } else {
        q.devices()
            .get(device)?
            .aspects
            .cable
            .as_ref()
            .map(|_| MadeOf::Cable)
    }
}

/// Why `part` cannot be the own part of `device`, a thing its records make one kind (doc 12 §3.1): the device a cabinet
/// names takes an enclosure, the device a plate surface names a mounting plate, a cable a cable; a part is of that kind
/// by its kind or by the section the kind has (a parts import that names no kind gives `device`, as Enclosure… takes
/// it). A valve terminal's blanking plate, which has no function, takes a part that can be one: see
/// [`may_be_blanking_plate`]. The one sentence of the part dialog's greyed row and of `part.assign`'s refusal ("A part of another kind: -UC1
/// takes an enclosure only"); `None` where it can, for a placeholder (its kind is not known yet), and for any other
/// device, whose function says what fits it.
pub fn kind_misfit(q: &Q, device: Id<Device>, part: &Part) -> Option<ew_l10n::Text> {
    let made = made_of(q, device)?;
    let s = &part.sections;
    let takes = match made {
        MadeOf::BlankingPlate => may_be_blanking_plate(part),
        MadeOf::Enclosure => part.kind == PartKind::Enclosure || s.enclosure.is_some(),
        MadeOf::MountingPlate => part.kind == PartKind::MountingPlate || s.mounting_plate.is_some(),
        MadeOf::Cable => part.kind == PartKind::Cable || !s.cable_cores.is_empty(),
    };
    if takes || part.is_placeholder() {
        return None;
    }
    let tag = crate::short_tag(q, device);
    Some(match made {
        MadeOf::BlankingPlate => text!("part-kind-only-blanking-plate", tag),
        MadeOf::Enclosure => text!("part-kind-only-enclosure", tag),
        MadeOf::MountingPlate => text!("part-kind-only-mounting-plate", tag),
        MadeOf::Cable => text!("part-kind-only-cable", tag),
    })
}

/// What lets `part`, which [`kind_misfit`] passes (and, for a cable, the count of its cores), stand at `device`, a
/// thing its records make one kind: the line the part dialog says under the part, where no function says what fits.
/// `None` for any other device.
pub fn kind_stands(q: &Q, device: Id<Device>, part: &Part) -> Option<ew_l10n::Text> {
    let made = made_of(q, device)?;
    if part.is_placeholder() {
        return Some(text!("part-kind-stands-placeholder"));
    }
    let tag = crate::short_tag(q, device);
    Some(match made {
        MadeOf::BlankingPlate => text!("part-kind-stands-blanking-plate", tag),
        MadeOf::Enclosure => text!("part-kind-stands-enclosure", tag),
        MadeOf::MountingPlate => text!("part-kind-stands-mounting-plate", tag),
        MadeOf::Cable if counts_cores(part) => text!("part-kind-stands-cores", tag),
        MadeOf::Cable => text!("part-kind-stands-cable", tag),
    })
}

/// [`kind_stands`] for several devices: names every device that has a kind record, instead of the first alone.
pub fn kind_stands_many(q: &Q, devices: &[Id<Device>], part: &Part) -> Option<ew_l10n::Text> {
    let matching: Vec<(Id<Device>, MadeOf)> = devices
        .iter()
        .copied()
        .filter_map(|d| made_of(q, d).map(|m| (d, m)))
        .collect();
    let &(_, first_kind) = matching.first()?;
    if part.is_placeholder() {
        return Some(text!("part-kind-stands-placeholder"));
    }
    if matching.len() == 1 {
        return kind_stands(q, matching[0].0, part);
    }
    let tags = matching
        .iter()
        .map(|(d, _)| crate::short_tag(q, *d))
        .collect::<Vec<_>>()
        .join(", ");
    let all_same = matching.iter().all(|(_, m)| *m == first_kind);
    Some(match (all_same, first_kind) {
        (true, MadeOf::Cable) if counts_cores(part) => text!("part-kind-stands-cores", tags),
        (true, MadeOf::Cable) => text!("part-kind-stands-cable-many", tags),
        _ => text!("part-kind-stands-many", tags),
    })
}

/// Whether the cores of `part` are counted against a cable's wires ([`crate::cable_room`]): a cable part that lists
/// them. The part dialog greys one that has no room.
pub fn counts_cores(part: &Part) -> bool {
    part.kind == PartKind::Cable && !part.sections.cable_cores.is_empty()
}

/// Whether `part` can be a valve terminal's blanking plate: a device, an accessory or a kind this version does not know,
/// that names neither a main function, a bus interface or a fitting of its own, nor another accessory it is. No part
/// says that it is a blanking plate; what says to be something else is none.
fn may_be_blanking_plate(part: &Part) -> bool {
    let s = &part.sections;
    matches!(
        part.kind,
        PartKind::Device | PartKind::Accessory | PartKind::Configured | PartKind::Unknown(_)
    ) && part.function_template.iter().all(|t| !t.main)
        && part.accessory_kind.is_none()
        && s.bus.is_none()
        && s.fluid.as_ref().is_none_or(|f| f.fitting.is_none())
}

/// Why the wired connection point `cp` of function `f`, which prints `cps`, is no pin of `part`: a contact whose pin
/// the part has on a contact of another kind, else a pin the part does not have.
fn missing(
    q: &Q,
    f: Id<Function>,
    cps: &[crate::Cp],
    cp: &crate::Cp,
    part: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> ContactMisfit {
    let contact = |k: &ContactKind| matches!(k, ContactKind::No | ContactKind::Nc | ContactKind::Co);
    let key = natural_key(&cp.designation);
    let is = (q.functions().get(f))
        .and_then(|f| q.fndefs().get(f.def))
        .map(|d| d.item.contact_kind.clone())
        .filter(contact);
    // The kinds of the part's contacts that have the pin.
    let on: Vec<ContactKind> = (part.function_template.iter().enumerate())
        .filter_map(|(n, t)| {
            let def = def_of(&t.fndef)?;
            let has = (part_lay::ends(part, n, Some(&def)).iter()).any(|e| natural_key(&e.name) == key);
            (has && contact(&def.contact_kind)).then_some(def.contact_kind)
        })
        .collect();
    let pin = cp.designation.clone();
    match is {
        Some(is) if !on.contains(&is) && !on.is_empty() => ContactMisfit::PinOnOtherContact {
            pin,
            pins: cps
                .iter()
                .map(|c| c.designation.as_str())
                .collect::<Vec<_>>()
                .join("-"),
            is,
            on: on[0].clone(),
        },
        _ => ContactMisfit::MissingPin { pin },
    }
}

/// Whether the CPs of function `f` stand in no part's CP pattern: a bus port's, which the part's bus section describes
/// (a station's DP port with its pins A and B), and those of the supply drawn with a valve terminal, which are the
/// supply plate's (its ports 1, 3 and 5; doc 11 §3.2).
fn beside_the_pattern(q: &Q, f: Id<Function>) -> bool {
    let Some(f) = q.functions().get(f) else {
        return false;
    };
    f.bus_port.is_some()
        || f.role != FnRole::Main && (q.fndefs().get(f.def)).is_some_and(|d| crate::is_supply_def(&d.item))
}

/// Why `part` does not fit `device` as its own part, `None` when it does: the first reason found ([`Misfit`]), in this
/// order: its function (`function_fits` false), a pin the device's own functions have wired that the part lacks
/// ([`part_pins`]), a clamp of the pattern with a cross-section range that a wire on it lies outside of (its effective
/// cross-section, doc 08 §4). A part without a CP pattern has its pins from its functions and is not judged by pins; a
/// clamp without a range takes any wire. A function whose pins no pattern describes is not judged
/// ([`beside_the_pattern`]). The second value says whether a clamp the device has wired has no cross-section range in
/// the part (doc 07 §4.3: such a clamp takes any wire, and the offer says that its clamp sizes are not given). `def_of`
/// gives the definition an entry of the part's template names, which the project may not hold.
pub fn fit_report(
    q: &Q,
    device: Id<Device>,
    part: &Part,
    function_fits: bool,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> (Option<Misfit>, bool) {
    if !function_fits {
        let main = part
            .function_template
            .iter()
            .find(|t| t.main)
            .or_else(|| part.function_template.first());
        return (
            Some(Misfit::Function {
                part: main.map(|t| t.fndef.clone()),
            }),
            false,
        );
    }
    use_fit(q, device, None, part, def_of)
}

/// Why `part` does not fit in the place of the part use `group` of `device`, the device's own (`None`) or an added part
/// by its number, by what the functions of that use have wired: [`fit_report`] without its first reason. An added part
/// stands beside the device's function and has no main function of its own, so its place asks only for the pins and
/// clamps (doc 07 §3.3.1).
pub fn use_fit(
    q: &Q,
    device: Id<Device>,
    group: Option<u16>,
    part: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> (Option<Misfit>, bool) {
    if part.cp_pattern.is_empty() {
        return (None, false);
    }
    let mut no_size = false;
    let partition = q.get::<PotentialPartition>(());
    let Some(dev) = q.devices().get(device) else {
        return (None, false);
    };
    // Each part use keeps its own functions: an added part those with its number, the own part the others.
    let of_use = |f: Id<Function>| {
        let n = q.functions().get(f).and_then(|f| f.added);
        n.filter(|n| dev.parts.iter().any(|u| u.added == Some(*n))) == group
    };
    let mut functions: Vec<_> = (q.idx().functions_of_device(device))
        .filter(|f| !beside_the_pattern(q, *f) && of_use(*f))
        .collect();
    functions.sort();
    let (pieces, gone) = pieces_of(q, dev, group, &functions, part, def_of);
    let mut blockers: Vec<ContactMisfit> = Vec::new();
    let mut first_clamp: Option<Misfit> = None;
    for f in functions {
        let cps = q.get::<FunctionCps>(f);
        let wired = q.idx().connected_cps_of_function(f);
        if gone.contains(&f) && !wired.is_empty() {
            let pins: Vec<&str> = cps.iter().map(|c| c.designation.as_str()).collect();
            blockers.push(ContactMisfit::Contact { pins: pins.join("-") });
            continue;
        }
        for (idx, mut conns) in wired {
            let Some(cp) = cps.iter().find(|c| c.idx == idx) else {
                continue;
            };
            let data = match judged(q, (f, cp), part, pieces.get(&f)) {
                Judged::Pin(data) => data,
                Judged::Unnamed => continue,
                Judged::Missing => {
                    blockers.push(missing(q, f, &cps, cp, part, def_of));
                    break;
                }
            };
            if crate::lead::moulded_pin(part, data) {
                continue;
            }
            let (Some(min), Some(max)) = (data.csa_min, data.csa_max) else {
                no_size = true;
                continue;
            };
            if first_clamp.is_some() {
                continue;
            }
            let Some(p) = partition.potential_at(EndpointKey::Cp(f, idx)) else {
                continue;
            };
            let props = q.get::<WirePropsOf>(p.id);
            conns.sort();
            for c in conns {
                for wire in props.by_connection.get(&c).into_iter().flatten() {
                    // A size in AWG or kcmil by its standard area (FT-2549).
                    let Some((given, csa)) = props
                        .wires
                        .get(wire)
                        .and_then(|e| e.csa.as_ref())
                        .and_then(|p| Some((p.value.clone(), p.value.area_mm2()?)))
                    else {
                        continue;
                    };
                    if !Csa::area_in(csa, Some(min), Some(max)) {
                        first_clamp = Some(Misfit::ClampTooSmall {
                            pin: cp.designation.clone(),
                            takes: (min, max),
                            wire: *wire,
                            csa: given,
                        });
                        break;
                    }
                }
                if first_clamp.is_some() {
                    break;
                }
            }
        }
    }
    if blockers.len() == 1 {
        return (Some(blockers.pop().unwrap().into_misfit()), false);
    }
    if blockers.len() > 1 {
        blockers.sort_by_key(|a| natural_key(a.sort_key()));
        return (Some(Misfit::Many(blockers)), false);
    }
    if let Some(clamp) = first_clamp {
        return (Some(clamp), false);
    }
    (None, no_size)
}
