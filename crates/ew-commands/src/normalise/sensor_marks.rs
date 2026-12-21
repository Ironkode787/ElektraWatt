// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-6 `sensor_marks` (doc 06 §3.2 row 3a, doc 11 §4.2, §3.4 rules 3 and 4): a cylinder sensor's mark
//! stands beside its actuator and follows it.
//!
//! - **A new mount.** For a `senses` link new in the transaction whose sensor's mark (the representation of its main
//!   function) is drawn on no page, or on other pages only than its actuator's main representation, it makes the mark
//!   there, or moves its first one there, at the derived place ([`ew_derive::sensor_mark_place`]). A new mark is drawn
//!   with the symbol of the sensor's part's main entry, else the project's symbol of the mark FnDef for a fluid page on
//!   the page's grid, in its arrangement `mark`; without either the mark stays undrawn.
//! - **A moved actuator.** For an actuator whose main representation the transaction changed, the marks of its
//!   sensors on the page it stood on that the transaction did not change go by the same distance when the
//!   representation was only moved on its page, else to their derived place on its page (turned, mirrored, exchanged,
//!   moved to another page). A mark the transaction moved itself stays where it was put.
//!
//! It runs before online numbering, so that a sensor is numbered on its mark's page. Idempotent: a second run finds the
//! marks on their actuator's page, and the ones it moved changed by the transaction.

use std::collections::BTreeSet;

use ew_derive::{MarkPlace, Q};
use ew_ids::Id;
use ew_model::AnyRow;
use ew_schema::{
    DeviceLink, DeviceLinkKind, Extra, Function, Kind, LibCopy, Part, RepType, Representation, SymbolDef,
};
use ew_units::{Nm, Pt2};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser N-FL-6.
#[derive(Clone, Copy, Debug, Default)]
pub struct SensorMarks;

/// What the normaliser does to one mark.
enum Step {
    /// Draws the mark function with the symbol at the place.
    Draw(Id<Function>, Id<SymbolDef>, MarkPlace),
    /// Puts the mark at the place.
    Put(Id<Representation>, MarkPlace),
    /// Moves the mark by the distance.
    Shift(Id<Representation>, Pt2),
}

/// The symbol a new mark of `sensor` (its mark function `mark`) is drawn with on a page of `grid`: its part's main
/// entry's own symbol, else the project's symbol of the mark FnDef for a fluid page on that grid.
fn mark_symbol(
    tx: &TxBuilder<'_>,
    q: &Q,
    sensor: Id<ew_schema::Device>,
    mark: Id<Function>,
    grid: ew_units::Grid,
) -> Option<Id<SymbolDef>> {
    let def = q.functions().get(mark)?.def;
    let part = q
        .devices()
        .get(sensor)
        .and_then(|d| d.own_part().and_then(|u| tx.get::<LibCopy<Part>>(u.part.copy)));
    let main = part
        .as_ref()
        .and_then(|p| p.item.function_template.iter().find(|e| e.main).cloned());
    match main {
        Some(entry) => super::part_functions::symbol_for(tx, &entry, def, &RepType::Fluid, grid),
        None => {
            let held: Vec<_> = tx.iter::<LibCopy<SymbolDef>>();
            super::drawing_symbol(held.iter().map(AsRef::as_ref), def, &RepType::Fluid, grid).map(|s| s.id)
        }
    }
}

impl Normaliser for SensorMarks {
    fn id(&self) -> &'static str {
        "sensor_marks"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let links: Vec<DeviceLink> = tx
            .changed_of(Kind::DeviceLink)
            .into_iter()
            .filter(|k| tx.is_new(k))
            .filter_map(|k| tx.get::<DeviceLink>(k.1.cast()))
            .filter(|l| l.kind == DeviceLinkKind::Senses)
            .map(|l| (*l).clone())
            .collect();
        let changed: BTreeSet<Id<Representation>> = tx
            .changed_of(Kind::Representation)
            .into_iter()
            .map(|k| k.1.cast())
            .collect();
        let mut moved: Vec<(Representation, Representation)> = Vec::new();
        for key in tx.changed_of(Kind::Representation) {
            if let (Some(AnyRow::Representation(now)), Some(AnyRow::Representation(before))) =
                (tx.row(&key), tx.base_row(&key))
                && (now.pos, now.page, now.orient, now.symbol, now.variant)
                    != (
                        before.pos,
                        before.page,
                        before.orient,
                        before.symbol,
                        before.variant,
                    )
            {
                moved.push(((*now).clone(), (*before).clone()));
            }
        }
        if links.is_empty() && moved.is_empty() {
            return Ok(false);
        }
        let model = tx.planning_model()?.clone();
        let q = Q::new(&model);
        let symbol_of = |rep: &Representation| q.symbols().get(rep.symbol).map(|s| s.item.clone());
        let mut steps: Vec<Step> = Vec::new();
        let put = |steps: &mut Vec<Step>, rep: &Representation, place: Option<MarkPlace>| {
            if let Some(p) = place.filter(|p| (p.page, p.pos, p.orient) != (rep.page, rep.pos, rep.orient)) {
                steps.push(Step::Put(rep.id, p));
            }
        };
        for l in &links {
            let (Some(mark), Some(at)) = (ew_derive::mark_function(&q, l.from), l.at.as_ref()) else {
                continue;
            };
            let Some(page) =
                (*q.get::<ew_derive::MainRep>(l.to)).and_then(|r| q.reps().get(r).map(|r| r.page))
            else {
                continue;
            };
            let reps: Vec<_> = q
                .idx()
                .reps_of_function(mark)
                .filter_map(|r| q.reps().get(r).cloned())
                .collect();
            if reps.iter().any(|r| r.page == page) {
                continue;
            }
            match reps.first() {
                Some(r) => {
                    let place = symbol_of(r).and_then(|s| ew_derive::sensor_mark_place(&q, l.to, at, &s));
                    put(&mut steps, r, place);
                }
                None => {
                    let grid = ew_derive::page_grid(&q, page);
                    let Some(symbol) = mark_symbol(tx, &q, l.from, mark, grid) else {
                        continue;
                    };
                    let place = q
                        .symbols()
                        .get(symbol)
                        .and_then(|s| ew_derive::sensor_mark_place(&q, l.to, at, &s.item));
                    if let Some(place) = place {
                        steps.push(Step::Draw(mark, symbol, place));
                    }
                }
            }
        }
        for (now, before) in &moved {
            let Some(device) = now
                .functions
                .first()
                .and_then(|f| q.functions().get(*f))
                .and_then(|f| f.device)
            else {
                continue;
            };
            if *q.get::<ew_derive::MainRep>(device) != Some(now.id) {
                continue;
            }
            let only_moved = (now.page, now.orient, now.symbol, now.variant)
                == (before.page, before.orient, before.symbol, before.variant);
            let by = Pt2::new(
                Nm(now.pos.x.0.saturating_sub(before.pos.x.0)),
                Nm(now.pos.y.0.saturating_sub(before.pos.y.0)),
            );
            for m in ew_derive::sensors_of(&q, device) {
                let (Some(mark), Some(at)) = (ew_derive::mark_function(&q, m.sensor), m.at.as_ref()) else {
                    continue;
                };
                for r in q.idx().reps_of_function(mark) {
                    let Some(rep) = q
                        .reps()
                        .get(r)
                        .filter(|x| x.page == before.page && !changed.contains(&r))
                    else {
                        continue;
                    };
                    if only_moved {
                        steps.push(Step::Shift(r, by));
                    } else {
                        let place =
                            symbol_of(rep).and_then(|s| ew_derive::sensor_mark_place(&q, device, at, &s));
                        put(&mut steps, rep, place);
                    }
                }
            }
        }
        drop(q);
        let changed_any = !steps.is_empty();
        for step in steps {
            match step {
                Step::Draw(function, symbol, place) => {
                    let id: Id<Representation> = tx.mint();
                    tx.insert(Representation {
                        id,
                        v: 1,
                        functions: vec![function],
                        page: place.page,
                        symbol,
                        variant: 0,
                        pos: place.pos,
                        orient: place.orient,
                        rep_type: RepType::Fluid,
                        pin_map: Default::default(),
                        text_slots: Default::default(),
                        arrangement: ew_mltext::Ident::from_input("mark").ok(),
                        anchor: None,
                        box_: None,
                        source_ref: None,
                        locked: false,
                        kept_texts: Default::default(),
                        extra: Extra::new(),
                    })?;
                }
                Step::Put(rep, place) => {
                    tx.update::<Representation>(rep, |r| {
                        r.page = place.page;
                        r.pos = place.pos;
                        r.orient = place.orient;
                    })?;
                }
                Step::Shift(rep, by) => {
                    tx.update::<Representation>(rep, |r| {
                        r.pos = Pt2::new(
                            Nm(r.pos.x.0.saturating_add(by.x.0)),
                            Nm(r.pos.y.0.saturating_add(by.y.0)),
                        );
                    })?;
                }
            }
        }
        Ok(changed_any)
    }
}
