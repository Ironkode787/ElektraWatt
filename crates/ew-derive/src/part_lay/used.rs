// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pins of a project's part copy that something is attached to (doc 14 §5.2.3 rule 8).

use super::*;
use ew_ids::{Id, v5};
use ew_schema::Function;

/// A connection point of a device that something is attached to, as its part's piece gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UsedPin {
    /// The piece of the part its function follows; `None` for a box drawn with the part's pins without following one.
    pub piece: Option<usize>,
    /// The pin of the part; `None` for a point of the piece's function.
    pub pin: Option<u16>,
    /// The name it goes by ([`crate::pin_names`]): the number the program gave it, else the part's.
    pub name: String,
    /// The function of the device.
    pub function: Id<Function>,
    /// The index an endpoint names it by.
    pub end: u16,
}

/// The pins of part copy `held` that a device of the project has something attached to: a wire or a tube, a potential,
/// a medium, a bond or a channel; in the devices' and the functions' order. A contact left over prints pins of no piece
/// ([`ew_model::left_over`]), and a piece is one function's ([`crate::formers`]).
pub fn used_pins(q: &Q, held: &LibCopy<Part>) -> Vec<UsedPin> {
    let ends = (q.connections().iter())
        .flat_map(|(_, c)| [&c.a, &c.b])
        .chain(q.table::<ew_schema::PotentialDef>().iter().map(|(_, p)| &p.at))
        .chain(q.table::<ew_schema::MediumDef>().iter().map(|(_, m)| &m.at))
        .chain((q.table::<ew_schema::Bond>().iter()).flat_map(|(_, b)| [&b.a, &b.b]))
        .chain((q.table::<ew_schema::Channel>().iter()).filter_map(|(_, c)| c.binding.as_ref()));
    let attached: BTreeSet<(Id<Function>, u16)> = ends
        .filter_map(|e| match e {
            Endpoint::Cp(f, idx) => Some((*f, *idx)),
            _ => None,
        })
        .collect();
    if attached.is_empty() {
        return Vec::new();
    }
    let idx = q.idx();
    let parts = q.parts();
    let mut out = Vec::new();
    for (d, device) in q.devices().iter() {
        if !device.parts.iter().any(|u| u.part.copy == held.id) {
            continue;
        }
        let mut functions: Vec<Id<Function>> = idx.functions_of_device(d).collect();
        functions.sort();
        // The piece each function has, of whichever use of the part.
        let has: BTreeMap<Id<Function>, usize> = (device.parts.iter())
            .filter(|u| u.part.copy == held.id)
            .flat_map(|u| crate::formers(q, d, u.added, held.id))
            .map(|f| (f.f, f.was))
            .collect();
        for f in functions {
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            let at: Vec<u16> = (attached.range((f, 0)..=(f, u16::MAX)))
                .map(|(_, i)| *i)
                .collect();
            if at.is_empty() || ew_model::left_over(function) {
                continue;
            }
            let uses = (device.parts.iter())
                .filter_map(|u| parts.get(u.part.copy).map(|p| (u.part.copy, u.added, &p.item)));
            let follows = template_entry_of_function(
                uses,
                function.added,
                function.template_entry,
                |t: &TemplateFn| {
                    let copy: Id<FnDef> = v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
                    copy == function.def
                },
            );
            // A function of another part of its device.
            if follows.as_ref().is_some_and(|(copy, _, _)| *copy != held.id) {
                continue;
            }
            let piece = has.get(&f).copied();
            let cps = q.get::<crate::FunctionCps>(f);
            for end in at {
                let Some(cp) = cps.iter().find(|c| c.idx == end) else {
                    continue;
                };
                let pin = cp.pin.as_ref().map(|(i, _)| *i);
                // A function that follows no piece has the part's pins or none of it.
                if piece.is_none() && pin.is_none() {
                    continue;
                }
                let name = crate::pin_names(q, f, end).into_iter().next();
                out.push(UsedPin {
                    piece,
                    pin,
                    name: name.unwrap_or_else(|| cp.designation.clone()),
                    function: f,
                    end,
                });
            }
        }
    }
    out
}
