// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a device's parts bring with them (doc 07 §2.5 "Accessories", FR-PRT-005, FR-REP-051): the one path.
//!
//! [`PartAccessories`] (`part_accessories(device)`) gives every accessory of a device from its parts' declarations,
//! with the device's choices applied (`Device.accessory_choices`): the `unit` accessories of its part uses and, for the
//! device of an enclosure, of its carriers by their length; for a strip, the `strip` accessories of its terminals'
//! parts ([`strip_accessories`], each after the last terminal that names it) and its end brackets ([`strip_bracket`],
//! counted per rail group by `group_accessories`, two on no rail). The parts list, the strip's length on its rail
//! (`strip_layout`), the end brackets of the layout and the checks read it and nothing else.
//!
//! A declaration counts the project's own copy of the item it names where the project has corrected that item
//! ([`accessory_part`]). An accessory whose copy the project does not hold is left out (a reference that names nothing, doc 05 §13.2), as
//! a part line whose copy is missing is.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    AccessoryChoice, AccessoryKind, AccessoryPer, Carrier, CarrierRef, Device, LibCopy, MountingSurface,
    Part, PartAccessory, PartKind, PartRef, Placement,
};
use ew_units::Dec3;

use crate::Q;
use crate::layout::GroupAccessories;
use crate::query::{Policy, Query};

/// One accessory of a device ([`PartAccessories`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DerivedAccessory {
    /// The part counted: the choice's part, else the part the declaration counts ([`accessory_part`]).
    pub part: PartRef,
    /// The accessory copy the declaration names (what a choice is keyed by).
    pub of: Id<Part>,
    /// The quantity in the counted part's order unit.
    pub qty: Dec3,
    /// The parts it comes with, in the order they name it (a strip's end plate named by two terminal parts).
    pub with: Vec<Id<Part>>,
    /// Per what it counts.
    pub per: AccessoryPer,
    /// What its rule counted (doc 13 §3.7 "Counted from"): the pieces or metres of the part it comes with (`unit`), the
    /// strip (`strip`, one), a strip's end brackets (`rail_group`).
    pub units: Dec3,
    /// What it is to a strip.
    pub kind: Option<AccessoryKind>,
    /// For a strip's `strip` accessory, the terminal it stands after; `None` for any other.
    pub after: Option<Id<Device>>,
}

/// The copy ID an accessory declaration names: `v5(NS_LIBCOPY, library ‖ item)`, the one key a declaration and its
/// choices (`AccessoryChoice::of`) are matched by.
pub fn accessory_copy(a: &PartAccessory) -> Id<Part> {
    ew_ids::v5::lib_copy_id(a.part.library.as_uuid(), a.part.item.as_uuid())
}

/// The part a declared accessory counts: the project's own copy of the item the declaration names where the project
/// holds one (a part corrected with an earlier program, whose `meta.source.fork_of` names that library and item; the
/// first in copy ID order), else the copy the declaration names ([`accessory_copy`]). The one resolver of a declaration:
/// the parts list, the consumables, a strip's length and end brackets and the checks count through it, while a choice
/// stays keyed by the declared copy.
pub fn accessory_part(q: &Q, a: &PartAccessory) -> Id<Part> {
    let (library, item) = (a.part.library.as_uuid(), a.part.item.as_uuid());
    q.parts()
        .iter()
        .find(|(_, c)| {
            c.item
                .meta
                .fork_of()
                .is_some_and(|f| f.library == library && f.item == item)
        })
        .map_or_else(|| accessory_copy(a), |(id, _)| id)
}

/// What `choices` make of the declared accessory `a`: the part counted ([`accessory_part`] where no choice names
/// one), or `None` when it is not taken (a choice without a part, or an optional accessory nobody took).
fn taken(q: &Q, choices: &[AccessoryChoice], a: &PartAccessory) -> Option<PartRef> {
    let of = accessory_copy(a);
    match choices.iter().find(|c| c.of == of) {
        Some(c) => c.part.clone(),
        None if a.optional => None,
        None => Some(PartRef::new(accessory_part(q, a))),
    }
}

/// The `unit` accessories of `units` pieces (or metres) of part `part` of the device `device`, with its choices applied;
/// without a cable among them where a pre-assembled cable of the project is that cable
/// ([`crate::lead::has_ordered_lead`]).
fn unit_accessories(q: &Q, device: &Device, part: Id<Part>, units: Dec3) -> Vec<DerivedAccessory> {
    let parts = q.parts();
    let Some(copy) = parts.get(part) else {
        return Vec::new();
    };
    copy.item
        .accessories
        .iter()
        .filter(|a| a.per == AccessoryPer::Unit)
        .filter_map(|a| {
            let counted = taken(q, &device.accessory_choices, a)?;
            let kind = &parts.get(counted.copy)?.item.kind;
            if *kind == PartKind::Cable && crate::lead::has_ordered_lead(q, device.id) {
                return None;
            }
            Some(DerivedAccessory {
                part: counted,
                of: accessory_copy(a),
                qty: a.qty.checked_mul(units).unwrap_or(Dec3(i64::MAX)),
                with: vec![part],
                per: AccessoryPer::Unit,
                units,
                kind: a.kind.clone(),
                after: None,
            })
        })
        .collect()
}

/// What one piece of part `part` that device `device` holds brings with it: the `unit` accessories of the part with the
/// device's choices applied, as [`PartAccessories`] counts them (a gland's locknut with the gland's cable, a terminal's
/// with the terminal). Empty for a missing device and a device that is not fitted. The one answer every list row of a
/// part reads to print what comes with it.
pub fn part_brings(q: &Q, device: Id<Device>, part: &PartRef) -> Vec<DerivedAccessory> {
    let Some(dev) = q.devices().get(device).cloned() else {
        return Vec::new();
    };
    if !crate::is_fitted(q, device) {
        return Vec::new();
    }
    unit_accessories(q, &dev, part.copy, Dec3::ONE)
}

/// The `unit` accessories of the carriers of the device of an enclosure, by each carrier's length in metres, with the
/// device's choices applied: a duct's cover is as long as the duct. `carriers` are the carriers to count.
pub fn carrier_accessories(q: &Q, device: &Device, carriers: &[Id<Carrier>]) -> Vec<DerivedAccessory> {
    let table = q.table::<Carrier>();
    let mut out: Vec<DerivedAccessory> = Vec::new();
    for c in carriers {
        let Some(part) = table.get(*c).and_then(|rec| rec.part.clone()) else {
            continue;
        };
        let metres = crate::layout::metres_of_nm(crate::layout::carrier_length(q, *c).unwrap_or(0));
        for a in unit_accessories(q, device, part.copy, metres) {
            match out.iter_mut().find(|o| o.part == a.part && o.of == a.of) {
                Some(o) => {
                    o.qty = Dec3(o.qty.0.saturating_add(a.qty.0));
                    o.units = Dec3(o.units.0.saturating_add(a.units.0));
                }
                None => out.push(a),
            }
        }
    }
    out
}

/// The terminals of a strip that are fitted, in strip order: those whose parts name what the strip is bought with.
fn strip_terminals(q: &Q, strip: Id<Device>) -> Vec<Arc<Device>> {
    let mut out = crate::layout::strip_terminals(q, strip);
    out.retain(|t| crate::is_fitted(q, t.id));
    out
}

/// The `strip` accessories of a strip (doc 07 §2.5): once per accessory its terminals' parts name, standing after the
/// last terminal that names it, in the order of the terminals they stand after, with the strip's choices applied. Empty
/// for a device that is not a strip.
pub fn strip_accessories(q: &Q, strip: &Device) -> Vec<DerivedAccessory> {
    if strip.aspects.strip.is_none() {
        return Vec::new();
    }
    let parts = q.parts();
    let mut out: Vec<DerivedAccessory> = Vec::new();
    for t in strip_terminals(q, strip.id) {
        for u in &t.parts {
            let Some(copy) = parts.get(u.part.copy) else {
                continue;
            };
            for a in copy
                .item
                .accessories
                .iter()
                .filter(|a| a.per == AccessoryPer::Strip)
            {
                let of = accessory_copy(a);
                let with = match out.iter().position(|o| o.of == of) {
                    Some(i) => {
                        let mut prev = out.remove(i);
                        if !prev.with.contains(&u.part.copy) {
                            prev.with.push(u.part.copy);
                        }
                        prev.with
                    }
                    None => vec![u.part.copy],
                };
                let Some(counted) = taken(q, &strip.accessory_choices, a) else {
                    continue;
                };
                if parts.get(counted.copy).is_none() {
                    continue;
                }
                out.push(DerivedAccessory {
                    part: counted,
                    of,
                    qty: a.qty,
                    with,
                    per: AccessoryPer::Strip,
                    units: Dec3::ONE,
                    kind: a.kind.clone(),
                    after: Some(t.id),
                });
            }
        }
    }
    out
}

/// Where a strip's end bracket comes from ([`strip_bracket`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BracketFrom {
    /// Step 1: the strip's choice of the bracket its terminals' parts declare.
    Choice,
    /// Step 2: a part use of kind `end_bracket` (a project made before accessories), its index in `Device.parts`:
    /// the rails count it on that part use's line, as before.
    PartUse(usize),
    /// Step 3, read after step 4: the `rail_group` accessory of the first of its terminals whose part names one.
    Declared,
    /// Step 4, read before step 3: an end bracket entry in `Strip.accessories` (`AccessoryKind::EndClamp` or a
    /// `PartKind::EndBracket` part), its index in `Strip.accessories`: the strip's choice of its bracket part where its
    /// terminals declare none, and an older project's bracket added by hand, which decides the part above a
    /// declaration. It stands at no place of its own: the rails count it (k + 1).
    StripAccessory(usize),
    /// Step 5: the first `PartKind::EndBracket` in the project's workshop stock (`WorkshopSettings.stock`).
    Stock,
}

/// Whether a strip's own accessory entry `a` is an end bracket (`AccessoryKind::EndClamp` or a part of kind
/// `PartKind::EndBracket`).
pub fn is_strip_end_bracket_accessory(q: &Q, a: &ew_schema::StripAccessory) -> bool {
    a.kind == AccessoryKind::EndClamp
        || q.table::<LibCopy<Part>>()
            .get(a.part.copy)
            .is_some_and(|c| c.item.kind == PartKind::EndBracket)
}

/// A strip's end bracket ([`strip_bracket`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StripBracket {
    /// The bracket part.
    pub part: PartRef,
    /// Its `mech.width` in nanometres (absent or negative: 0): the width the strip declares to its rail.
    pub width: i128,
    /// Where it comes from.
    pub from: BracketFrom,
    /// The declaration it answers (`None` for the older part use, a promoted strip accessory, or workshop stock):
    /// its accessory copy, quantity per bracket, kind and the part it comes with.
    pub declared: Option<DeclaredBracket>,
}

/// The `rail_group` declaration a strip's end bracket answers ([`StripBracket::declared`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeclaredBracket {
    /// The accessory copy the declaration names.
    pub of: Id<Part>,
    /// The quantity per bracket.
    pub qty: Dec3,
    /// What it is to a strip.
    pub kind: Option<AccessoryKind>,
    /// The part it comes with.
    pub with: Id<Part>,
}

/// The `rail_group` accessory the first of `terminals` (in strip order) whose part names one declares, with that part.
fn bracket_declaration(q: &Q, terminals: &[Arc<Device>]) -> Option<(PartAccessory, Id<Part>)> {
    let parts = q.table::<LibCopy<Part>>();
    terminals.iter().find_map(|t| {
        t.parts.iter().find_map(|u| {
            let copy = parts.get(u.part.copy)?;
            let a = copy
                .item
                .accessories
                .iter()
                .find(|a| a.per == AccessoryPer::RailGroup)?;
            Some((a.clone(), u.part.copy))
        })
    })
}

/// The end bracket a strip's terminals declare (`rail_group`), taken or not: what a choice of its bracket part is keyed
/// by. `None` where no terminal's part names one, or for a device that is not a strip.
pub fn declared_bracket(q: &Q, strip: &Device) -> Option<DeclaredBracket> {
    strip.aspects.strip.as_ref()?;
    let (a, with) = bracket_declaration(q, &strip_terminals(q, strip.id))?;
    Some(DeclaredBracket {
        of: accessory_copy(&a),
        qty: a.qty,
        kind: a.kind,
        with,
    })
}

/// `strip_bracket(strip)`: the end bracket of a strip (doc 12 §3.4), read in the order 1, 2, 4, 3, 5, the first match
/// winning:
/// 1. the strip's choice of the bracket its terminals declare (an explicit empty choice opts out: `None`);
/// 2. an end bracket it holds as a part use (a project made before accessories);
/// 4. an end bracket in `Strip.accessories` (`AccessoryKind::EndClamp` or `PartKind::EndBracket`): the strip's own
///    choice of its bracket part, which a person made by hand, so it decides above what its terminals declare;
/// 3. the non-optional `rail_group` accessory of the first of its terminals (in strip order) whose part names one,
///    resolved via [`accessory_part`];
/// 5. the first workshop-stock `PartKind::EndBracket`, for a non-empty strip.
///
/// Steps 4 and 5 are opted out of by an empty choice whose `of` is an end bracket part (Leave off on an End bracket
/// row of a strip whose terminals declare none). `None` when no step yields a bracket, or for a device that is not a
/// strip.
pub fn strip_bracket(q: &Q, strip: &Device) -> Option<StripBracket> {
    let strip_aspect = strip.aspects.strip.as_ref()?;
    let parts = q.table::<LibCopy<Part>>();
    let width = |p: Id<Part>| {
        parts
            .get(p)
            .and_then(|c| c.item.mech.as_ref())
            .and_then(|m| m.width)
            .map_or(0, |w| i128::from(w.0).max(0))
    };
    let terminals = strip_terminals(q, strip.id);
    let declared = bracket_declaration(q, &terminals);
    // Step 1: explicit choice on a declared rail_group accessory (None part opts out completely).
    if let Some((a, with)) = &declared {
        let of = accessory_copy(a);
        if let Some(choice) = strip.accessory_choices.iter().find(|c| c.of == of) {
            let part = choice.part.clone()?;
            parts.get(part.copy)?;
            return Some(StripBracket {
                width: width(part.copy),
                part,
                from: BracketFrom::Choice,
                declared: Some(DeclaredBracket {
                    of,
                    qty: a.qty,
                    kind: a.kind.clone(),
                    with: *with,
                }),
            });
        }
    }
    // Step 2: older part use of kind EndBracket.
    let older = strip.parts.iter().position(|u| {
        parts
            .get(u.part.copy)
            .is_some_and(|c| c.item.kind == PartKind::EndBracket)
    });
    if let Some(i) = older {
        let part = strip.parts[i].part.clone();
        return Some(StripBracket {
            width: width(part.copy),
            part,
            from: BracketFrom::PartUse(i),
            declared: None,
        });
    }
    // An empty choice of an end bracket part opts out of steps 4 and 5 (a declared bracket's own choice is step 1's).
    let opted_out = strip.accessory_choices.iter().any(|c| {
        c.part.is_none()
            && parts
                .get(c.of)
                .is_some_and(|p| p.item.kind == PartKind::EndBracket)
    });
    if opted_out {
        return None;
    }
    // Step 4: the strip's own bracket entry in Strip.accessories, above what its terminals declare.
    if let Some((i, a)) = strip_aspect
        .accessories
        .iter()
        .enumerate()
        .find(|(_, a)| is_strip_end_bracket_accessory(q, a) && parts.get(a.part.copy).is_some())
    {
        return Some(StripBracket {
            width: width(a.part.copy),
            part: a.part.clone(),
            from: BracketFrom::StripAccessory(i),
            declared: None,
        });
    }
    // Step 3: non-optional declared rail_group accessory.
    if let Some((a, with)) = declared {
        if !a.optional {
            let of = accessory_copy(&a);
            let counted = accessory_part(q, &a);
            if parts.get(counted).is_some() {
                return Some(StripBracket {
                    part: PartRef::new(counted),
                    width: width(counted),
                    from: BracketFrom::Declared,
                    declared: Some(DeclaredBracket {
                        of,
                        qty: a.qty,
                        kind: a.kind.clone(),
                        with,
                    }),
                });
            }
        }
    }
    // Step 5: first workshop-stock PartKind::EndBracket for a non-empty strip.
    if terminals.is_empty() {
        return None;
    }
    let stock_part = q
        .project()
        .settings
        .workshop
        .stock
        .iter()
        .find(|r| {
            parts
                .get(r.copy)
                .is_some_and(|c| c.item.kind == PartKind::EndBracket)
        })?
        .clone();
    Some(StripBracket {
        width: width(stock_part.copy),
        part: stock_part,
        from: BracketFrom::Stock,
        declared: None,
    })
}

/// The end brackets the rails attribute to a strip (`group_accessories`), over every rail its placements are on, with
/// the surfaces of the rails that hold them; `None` when it stands on no rail (not placed, or placed on a surface or a
/// duct). A strip on a rail whose run gives it no bracket (the strip before it declares none) holds 0: placed without a
/// bracket is not off the rail.
pub fn placed_brackets(q: &Q, strip: Id<Device>) -> Option<(usize, BTreeSet<Id<MountingSurface>>)> {
    let placements = q.table::<Placement>();
    let table = q.table::<Carrier>();
    let carriers: BTreeSet<Id<Carrier>> = q
        .idx()
        .placements_of_device(strip)
        .filter_map(|p| match placements.get(p)?.carrier {
            CarrierRef::Carrier(c) => Some(c),
            _ => None,
        })
        .filter(|c| {
            table
                .get(*c)
                .is_some_and(|rec| rec.kind == ew_schema::CarrierKind::Rail)
        })
        .collect();
    if carriers.is_empty() {
        return None;
    }
    let mut count = 0usize;
    let mut surfaces = BTreeSet::new();
    for c in carriers {
        let n = q.get::<GroupAccessories>(c).count_of(strip);
        if n > 0 {
            count = count.saturating_add(n);
            if let Some(rec) = table.get(c) {
                surfaces.insert(rec.surface);
            }
        }
    }
    Some((count, surfaces))
}

/// How many end brackets a strip takes, whatever names its bracket part ([`strip_bracket`]): on a rail those its rails
/// give it ([`placed_brackets`], 0 where its run gives it none), on no rail two. The one count of the parts list, the
/// assembly list and the legend.
pub fn bracket_count(q: &Q, strip: Id<Device>) -> usize {
    placed_brackets(q, strip).map_or(2, |(n, _)| n)
}

/// `part_accessories(device)`: every accessory of a device (see the module documentation), in order: the `unit`
/// accessories of its part uses (`Device.parts` order), those of its enclosures' carriers, then for a strip its `strip`
/// accessories and its end brackets (`rail_group`: the brackets the rails attribute to it, two on no rail, each of the
/// declared quantity; none for an end bracket held as a part use, which its own line counts). Empty for a missing
/// device and a device that is not fitted.
#[derive(Debug)]
pub struct PartAccessories;

impl Query for PartAccessories {
    type Key = Id<Device>;
    type Value = Vec<DerivedAccessory>;
    const FAMILY: &'static str = "part_accessories";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<DerivedAccessory>> {
        let Some(dev) = q.devices().get(*key).cloned() else {
            return Arc::new(Vec::new());
        };
        if !crate::is_fitted(q, *key) {
            return Arc::new(Vec::new());
        }
        let mut out: Vec<DerivedAccessory> = dev
            .parts
            .iter()
            .flat_map(|u| unit_accessories(q, &dev, u.part.copy, u.qty))
            .collect();
        // Unit accessories of a cable's derived glands (e.g. metric locknuts paired with cable glands).
        if dev.aspects.cable.is_some() {
            let mut spaces: Vec<Id<ew_schema::LayoutSpace>> =
                q.table::<ew_schema::LayoutSpace>().ids().collect();
            spaces.sort();
            for s in spaces {
                for g in q
                    .get::<crate::layout::CableGlands>(s)
                    .iter()
                    .filter(|g| g.cable == *key)
                {
                    if let Ok(part) = &g.part {
                        for a in unit_accessories(q, &dev, part.copy, Dec3::ONE) {
                            match out.iter_mut().find(|o| o.part == a.part && o.of == a.of) {
                                Some(o) => {
                                    o.qty = Dec3(o.qty.0.saturating_add(a.qty.0));
                                    o.units = Dec3(o.units.0.saturating_add(a.units.0));
                                }
                                None => out.push(a),
                            }
                        }
                    }
                }
            }
        }
        out.extend(carrier_accessories(
            q,
            &dev,
            &crate::bom::enclosure_carriers(q, *key),
        ));
        out.extend(strip_accessories(q, &dev));
        if let Some(b) = strip_bracket(q, &dev).filter(|_| bracket_count(q, *key) > 0) {
            let n = bracket_count(q, *key);
            let n = Dec3::from_int(i64::try_from(n).unwrap_or(i64::MAX)).unwrap_or(Dec3(i64::MAX));
            if let Some(DeclaredBracket { of, qty, kind, with }) = b.declared {
                out.push(DerivedAccessory {
                    part: b.part,
                    of,
                    qty: qty.checked_mul(n).unwrap_or(Dec3(i64::MAX)),
                    with: vec![with],
                    per: AccessoryPer::RailGroup,
                    units: n,
                    kind,
                    after: None,
                });
            } else if matches!(b.from, BracketFrom::Stock | BracketFrom::StripAccessory(_)) {
                let of = b.part.copy;
                out.push(DerivedAccessory {
                    part: b.part,
                    of,
                    qty: n,
                    with: Vec::new(),
                    per: AccessoryPer::RailGroup,
                    units: n,
                    kind: Some(AccessoryKind::EndClamp),
                    after: None,
                });
            }
        }
        Arc::new(out)
    }
}
