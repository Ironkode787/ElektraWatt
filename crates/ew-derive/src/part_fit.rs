// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What fits a device (doc 07 §4.3 "What fits", FR-PRT-015, FR-DEV-033): [`part_fit`] judges a part for a device by the
//! pins and clamps the device has wired, and [`fit_report`] says too whether a wired clamp has no size given; the part
//! dialog (`ew-api`'s `part_offers`) asks it for every offer and words the first reason found. Whether the part's function is the device's is the caller's (it ranks the offers by it
//! already) and comes in as `function_fits`. Nothing is stored.

use ew_ids::Id;
use ew_mltext::natural_key;
use ew_model::EndpointKey;
use ew_schema::{
    Connection, CpData, Csa, Device, Enclosure, FnDef, FnRole, Function, LibRef, MountingSurface, Part,
    PartKind, SurfaceKind,
};
use ew_units::Dec3;

use crate::Q;
use crate::cps::FunctionCps;
use crate::potentials::PotentialPartition;
use crate::wire_props::WirePropsOf;

/// Why a part does not fit a device: the first reason found, in this order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Misfit {
    /// A part of another kind: no template function the device's main function can become.
    Function {
        /// The FnDef of the part's main template function (its first `main` entry, else its first), whose kind the
        /// sentence names beside the device's; `None` for a part without a template.
        part: Option<LibRef>,
    },
    /// The part has no pin of the designation `pin`, which the device has wired.
    MissingPin {
        /// The designation as the device prints it.
        pin: String,
    },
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

/// `part_fit(device, part)`: `None` when `part` fits `device`, else the first reason it does not ([`Misfit`]): its
/// function (`function_fits` false), a pin the device has wired that the part's pattern lacks ([`pin_of`]), a clamp of the pattern with a cross-section range that a wire on it lies outside of (its
/// effective cross-section, doc 08 §4). A part without a CP pattern has its pins from its functions and is not judged
/// by pins; a clamp without a range takes any wire. A function whose pins no pattern describes is not judged
/// ([`beside_the_pattern`]).
pub fn part_fit(q: &Q, device: Id<Device>, part: &Part, function_fits: bool) -> Option<Misfit> {
    let held = |r: &LibRef| {
        let copy = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        q.fndefs().get(copy).map(|c| c.item.clone())
    };
    fit_report(q, device, part, function_fits, &held).0
}

/// The pin of `part` that is connection point `cp` of a device: the one of its name (natural-normalised); for a point
/// that has its name from no part yet, else the one whose function, given by `def_of`, names it so (a power supply's +
/// is the +1 of a part with two).
fn pin_of<'p>(
    part: &'p Part,
    cp: &crate::Cp,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> Option<&'p CpData> {
    let key = natural_key(&cp.designation);
    let mut pins = part.cp_pattern.iter();
    if let Some(named) = pins.find(|d| natural_key(d.designation.as_str()) == key) {
        return Some(named);
    }
    if cp.pin.is_some() {
        return None;
    }
    let pattern: Vec<u16> = part.cp_pattern.iter().map(|d| d.idx).collect();
    let idx = part.function_template.iter().find_map(|t| {
        let def = def_of(&t.fndef)?;
        let named =
            |i: u16| (def.cps.iter()).any(|c| c.idx == i && natural_key(c.designation.as_str()) == key);
        (t.function_cps(&pattern, Some(&def)).into_iter())
            .find(|p| p.def.is_some_and(named))
            .map(|p| p.pattern)
    })?;
    part.cp_pattern.iter().find(|d| d.idx == idx)
}

/// Why `part` cannot be the own part of `device`, a thing its records make one kind (doc 12 §3.1): the device a cabinet
/// names takes an enclosure, the device a plate surface names a mounting plate, a cable a cable; a part is of that kind
/// by its kind or by the section the kind has (a parts import that names no kind gives `device`, as Enclosure… takes
/// it). A valve terminal's blanking plate, which has no function, takes a part that can be one: see
/// [`may_be_blanking_plate`]. The one sentence of the part dialog's greyed row and of `part.assign`'s refusal ("A part of another kind: -UC1
/// takes an enclosure only"); `None` where it can, for a placeholder (its kind is not known yet), and for any other
/// device, whose function says what fits it.
pub fn kind_misfit(q: &Q, device: Id<Device>, part: &Part) -> Option<ew_l10n::Text> {
    let s = &part.sections;
    if crate::is_blanking_plate(q, device) {
        let tag = crate::short_tag(q, device);
        return (!may_be_blanking_plate(part) && !part.is_placeholder())
            .then(|| text!("part-kind-only-blanking-plate", tag));
    }
    let (own, by_section) = if q.table::<Enclosure>().iter().any(|(_, e)| e.device == device) {
        (PartKind::Enclosure, s.enclosure.is_some())
    } else if (q.table::<MountingSurface>().iter())
        .any(|(_, s)| s.kind == SurfaceKind::Plate && s.device == Some(device))
    {
        (PartKind::MountingPlate, s.mounting_plate.is_some())
    } else if q.devices().get(device)?.aspects.cable.is_some() {
        (PartKind::Cable, !s.cable_cores.is_empty())
    } else {
        return None;
    };
    if own == part.kind || by_section || part.is_placeholder() {
        return None;
    }
    let tag = crate::short_tag(q, device);
    Some(match own {
        PartKind::Enclosure => text!("part-kind-only-enclosure", tag),
        PartKind::MountingPlate => text!("part-kind-only-mounting-plate", tag),
        _ => text!("part-kind-only-cable", tag),
    })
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

/// [`part_fit`], and whether a clamp the device has wired has no cross-section range in the part (doc 07 §4.3: such a
/// clamp takes any wire, and the offer says that its clamp sizes are not given). `def_of` gives the definition an entry
/// of the part's template names, which the project may not hold.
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
    if part.cp_pattern.is_empty() {
        return (None, false);
    }
    let mut no_size = false;
    let partition = q.get::<PotentialPartition>(());
    let mut functions: Vec<_> = (q.idx().functions_of_device(device))
        .filter(|f| !beside_the_pattern(q, *f))
        .collect();
    functions.sort();
    for f in functions {
        let cps = q.get::<FunctionCps>(f);
        for (idx, mut conns) in q.idx().connected_cps_of_function(f) {
            let Some(cp) = cps.iter().find(|c| c.idx == idx) else {
                continue;
            };
            let Some(data) = pin_of(part, cp, def_of) else {
                return (
                    Some(Misfit::MissingPin {
                        pin: cp.designation.clone(),
                    }),
                    false,
                );
            };
            if crate::lead::moulded_pin(part, data) {
                continue;
            }
            let (Some(min), Some(max)) = (data.csa_min, data.csa_max) else {
                no_size = true;
                continue;
            };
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
                        return (
                            Some(Misfit::ClampTooSmall {
                                pin: cp.designation.clone(),
                                takes: (min, max),
                                wire: *wire,
                                csa: given,
                            }),
                            false,
                        );
                    }
                }
            }
        }
    }
    (None, no_size)
}
