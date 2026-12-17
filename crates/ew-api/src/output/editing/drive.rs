// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drive a cylinder in the window (doc 11 §7.1 rules 10, 13 and 15): the parts the Drive card offers
//! ([`Session::drive_offers`]), the `valve.drive` it sends with the library documents it needs
//! ([`Session::drive_command`]) and its ghost on the page ([`Session::drive_ghost`]).
//!
//! Not here: the column's rules (`ew_derive::drive_column`); the command (`valve.drive` of ew-commands); the card
//! (`shell/fluid/drive.rs` of ew-viewmodel).

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_derive::Q;
use ew_derive::drive_column::{self, ColumnChoice, ColumnSymbol, Extends, Misfit, Piece, Speed};
use ew_ids::{Id, Uuid};
use ew_model::Model;
use ew_schema::{
    Connection, Device, FnDef, Kind, LibDocument, LibRef, Page, Part, Representation, SymbolDef,
};
use ew_units::{Pt2, Rect};
use serde_json::Value;

use super::catalogue::{box_symbol, fndef_of};
use super::shape::shape_of;
use crate::commands::{
    DriveValve, ExtendsParam, OccupancyParam, SetValveOccupancy, SpeedParam, ValveStateParam,
};
use crate::{AnyCommand, Session};

/// What a part offered for a column is (rule 15), by its main function's category.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveKind {
    /// A cylinder (`CylinderFluid` but a gripper or a swivel unit): the heading Cylinders.
    Cylinder,
    /// A gripper (`CylinderFluid`, `Gripper`).
    Gripper,
    /// A swivel unit (`CylinderFluid`, `SemiRotary`).
    Swivel,
    /// A one-way flow control (`FlowControl`, `OneWay`).
    FlowControl,
    /// A throttle (`FlowControl`, `Throttle`).
    Throttle,
}

impl DriveKind {
    /// The kind a FnDef makes a part whose main function it is; `None` for a part no column places.
    fn of(def: &FnDef) -> Option<DriveKind> {
        match (def.category.0.as_str(), def.category.1.as_str()) {
            ("CylinderFluid", "Gripper") => Some(DriveKind::Gripper),
            ("CylinderFluid", "SemiRotary") => Some(DriveKind::Swivel),
            ("CylinderFluid", _) => Some(DriveKind::Cylinder),
            ("FlowControl", "OneWay") => Some(DriveKind::FlowControl),
            ("FlowControl", "Throttle") => Some(DriveKind::Throttle),
            _ => None,
        }
    }

    /// Whether it is an actuator: a cylinder, a gripper or a swivel unit.
    pub fn actuator(self) -> bool {
        matches!(self, DriveKind::Cylinder | DriveKind::Gripper | DriveKind::Swivel)
    }
}

/// One part the Drive card offers for its actuator or its speed control.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DriveOffer {
    /// The part copy's ID (the ID its copy has, or will have, in the project).
    pub part: Uuid,
    /// What it is.
    pub kind: DriveKind,
    /// Its description and part number ("Cylinder double-acting, bore 32 mm, stroke 100 mm · EW-GEN-CYL-1"); the part
    /// number alone without a description.
    pub words: String,
    /// Whether the project holds it (In this project), else a library's (Libraries).
    pub held: bool,
    /// How many ports a valve drives: an actuator's `consumer` ports (one for a single-acting one).
    pub ports: usize,
}

/// One symbol of a ghost: its outline at orientation A ([`super::SymbolShape::outline`]), its orientation (`0..=7`)
/// and its insertion point on the page.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GhostSymbol {
    /// The outline's polylines, relative to the insertion point.
    pub outline: Arc<[Vec<(i64, i64)>]>,
    /// The orientation.
    pub orient: u8,
    /// The insertion point, page nm.
    pub at: (i64, i64),
}

/// The ghost of a column on its page (rules 13 and 15), in page nm.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DriveGhost {
    /// The page the column stands on.
    pub page: Uuid,
    /// Its symbols.
    pub symbols: Vec<GhostSymbol>,
    /// Its tubes, each its route.
    pub tubes: Vec<Vec<(i64, i64)>>,
    /// Without an actuator chosen, the rectangle of a column of the starter's 32/100 cylinder, drawn dashed alone.
    pub frame: Option<Rect>,
    /// The actuator's tag and function text ("-203M1 · Clamp 1") and the top-left corner of its symbol, where the
    /// command would make it; `None` for a column the command refuses.
    pub chip: Option<((i64, i64), String)>,
    /// What a column that does not fit would cross: each item's rectangle.
    pub crossed: Vec<Rect>,
    /// Its parts outside the drawing area.
    pub outside: Vec<Rect>,
}

/// One position of a valve terminal in the Drive card's Position list (rule 15), in position order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DrivePosition {
    /// The module it is on (the terminal itself for a terminal without modules).
    pub module: Uuid,
    /// The position, 1-based.
    pub position: u32,
    /// The valve it holds; `None` for an empty position or a blanking plate.
    pub valve: Option<Uuid>,
    /// That valve's tag and its function text ("Spare"); empty without a valve.
    pub tag: String,
    /// The valve's function text.
    pub function: String,
    /// Whether it holds a blanking plate.
    pub blank: bool,
    /// Why no column can be drawn from it, `valve.drive`'s refusal before an actuator is chosen (it drives already, a
    /// tube leaves a working port, a blanking plate, …); `None` where a column can stand, an empty position among them.
    pub reason: Option<crate::Text>,
}

/// The refusals of `valve.drive` that only ask for a choice the card makes (the actuator, the valve of an empty
/// position): a position refused so can still drive.
const CHOICE_REFUSALS: [&str; 2] = ["refusal-drive-no-actuator", "refusal-drive-no-valve"];

/// The starter's 32/100 cylinder, whose column the ghost outlines while no actuator is chosen (rule 15).
const FRAME_CYLINDER: &str = "EW-GEN-CYL-1";

/// A point as the window's overlays take it.
fn pt(p: Pt2) -> (i64, i64) {
    (p.x.0, p.y.0)
}

/// The valve at position `position` of `module`, and its cell's index among `terminal`'s cells.
fn cell_of(
    q: &Q,
    terminal: Id<Device>,
    module: Id<Device>,
    position: u32,
) -> Option<(usize, Option<Id<Device>>)> {
    ew_derive::terminal_cells(q, terminal)
        .iter()
        .enumerate()
        .find(|(_, c)| c.module == module && c.position == position)
        .map(|(i, c)| {
            let valve = match &c.slot {
                ew_derive::ValveSlot::Valve { device, .. } => Some(*device),
                _ => None,
            };
            (i, valve)
        })
}

/// The valve `cmd` names: its `valve`, else the valve at its position; `None` for an empty position.
fn named_valve(q: &Q, cmd: &DriveValve) -> Option<Id<Device>> {
    cmd.valve.or_else(|| {
        let terminal = cmd.terminal?;
        cell_of(q, terminal, cmd.module.unwrap_or(terminal), cmd.position?)?.1
    })
}

/// The page the column of `cmd` stands on: its valve's ([`drive_column::column_rep`]), else that of the part of the
/// terminal whose cell is the position (`ew_derive::cell_part`).
fn column_page(q: &Q, cmd: &DriveValve) -> Option<Id<Page>> {
    if let Some(valve) = named_valve(q, cmd) {
        return drive_column::column_rep(q, valve).map(|(_, page)| page);
    }
    let terminal = cmd.terminal?;
    let (cell, _) = cell_of(q, terminal, cmd.module.unwrap_or(terminal), cmd.position?)?;
    Some(ew_derive::cell_part(q, terminal, cell)?.page)
}

/// A rectangle as the polyline of its outline.
fn ring(r: Rect) -> Vec<(i64, i64)> {
    let (lo, hi) = (r.min(), r.max());
    vec![pt(lo), (hi.x.0, lo.y.0), pt(hi), (lo.x.0, hi.y.0), pt(lo)]
}

/// The parts of `r` outside `area`: above, left, right and below it.
fn outside(r: Rect, area: Rect) -> Vec<Rect> {
    let (lo, hi, alo, ahi) = (r.min(), r.max(), area.min(), area.max());
    let rect = |x0, y0, x1, y1| Rect::from_points(Pt2::new(x0, y0), Pt2::new(x1, y1));
    let (top, bottom) = (lo.y.max(alo.y), hi.y.min(ahi.y));
    let mut out = Vec::new();
    if lo.y < alo.y {
        out.push(rect(lo.x, lo.y, hi.x, alo.y));
    }
    if hi.y > ahi.y {
        out.push(rect(lo.x, ahi.y, hi.x, hi.y));
    }
    if lo.x < alo.x && top < bottom {
        out.push(rect(lo.x, top, alo.x, bottom));
    }
    if hi.x > ahi.x && top < bottom {
        out.push(rect(ahi.x, top, hi.x, bottom));
    }
    out
}

/// The polylines of a ghost's crossings, as the window outlines them in `canvas.conflict`.
pub fn crossed_outlines(ghost: &DriveGhost) -> Vec<Vec<(i64, i64)>> {
    ghost.crossed.iter().map(|r| ring(*r)).collect()
}

impl Session {
    /// The main template entry's FnDef of part copy `part`, held by the project or a library's: the embedded copy, else
    /// the starter's, else the library's.
    fn drive_part_def(&self, q: &Q, part: Uuid) -> Option<(Id<FnDef>, FnDef)> {
        let item = q
            .parts()
            .get(Id::from_uuid(part))
            .map(|c| c.item.clone())
            .or_else(|| match self.libraries().resolve(&self.library_part_ref(part)?) {
                Ok(LibDocument::Part(c)) => Some(c.item),
                _ => None,
            })?;
        let entry = item.function_template.iter().find(|e| e.main)?;
        self.drive_def(q, &entry.fndef)
    }

    /// A FnDef by its reference: the embedded copy, else the starter's, else the library's.
    fn drive_def(&self, q: &Q, r: &LibRef) -> Option<(Id<FnDef>, FnDef)> {
        fndef_of(q, r)
            .map(|c| (c.id, c.item.clone()))
            .or_else(|| match self.libraries().resolve(r) {
                Ok(LibDocument::Fndef(c)) => Some((c.id, c.item)),
                _ => None,
            })
    }

    /// The parts the Drive card offers for an actuator and a speed control (rule 15): the project's, then My parts' and
    /// the installed libraries', then the starter library's, each group by part number in natural order. The card
    /// puts the one used last first and heads the actuators by [`DriveKind`].
    pub fn drive_offers(&self) -> Vec<DriveOffer> {
        let q = self.query();
        let starter = ew_schema::starter::LIBRARY;
        let langs = q.project().languages.as_ref().map(|l| l.source.clone());
        let mut out: Vec<(u8, String, DriveOffer)> = Vec::new();
        let mut seen: BTreeSet<Uuid> = BTreeSet::new();
        let mut push = |rank: u8, id: Uuid, part: &Part| {
            let Some(entry) = part.function_template.iter().find(|e| e.main) else {
                return;
            };
            let Some((kind, ports)) = self
                .drive_def(&q, &entry.fndef)
                .and_then(|(_, d)| Some((DriveKind::of(&d)?, drive_column::actuator_ports(&d).len())))
            else {
                return;
            };
            if !seen.insert(id) {
                return;
            }
            let number = part.part_number.as_str().to_owned();
            let description = ew_derive::text_in(&part.description, langs.as_ref());
            let words = if description.is_empty() {
                number.clone()
            } else {
                format!("{description} · {number}")
            };
            out.push((
                rank,
                number,
                DriveOffer {
                    part: id,
                    kind,
                    words,
                    held: rank == 0,
                    ports,
                },
            ));
        };
        for (id, p) in q.parts().iter() {
            push(0, id.as_uuid(), &p.item);
        }
        for c in self.library_parts() {
            push(
                if c.library_id.as_uuid() == starter { 2 } else { 1 },
                c.id.as_uuid(),
                &c.item,
            );
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| ew_mltext::natural_cmp(&a.1, &b.1)));
        out.into_iter().map(|(_, _, o)| o).collect()
    }

    /// The library documents `cmd` needs that the project does not hold (its `copies`): each part's closure, the cell's
    /// documents of a valve that fills a position (`cell_copies`), and on the page's grid the symbol that draws each
    /// piece's main function (an actuator, a speed control, a sensor's mark) where the project holds none.
    ///
    /// # Errors
    ///
    /// A part whose definitions no library holds, in words.
    fn drive_copies(&self, cmd: &DriveValve) -> Result<Vec<Value>, crate::Text> {
        let q = self.query();
        let page = column_page(&q, cmd);
        let grid = page.and_then(|p| q.pages().get(p)).map(|p| p.grid);
        let mut copies: Vec<Value> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut add = |docs: Vec<Value>| {
            for d in docs {
                if seen.insert(d.get("id").map(Value::to_string).unwrap_or_default()) {
                    copies.push(d);
                }
            }
        };
        let parts = [cmd.fill, cmd.actuator, cmd.speed_part, cmd.sensor_part];
        for part in parts.into_iter().flatten() {
            match self.starter_embed_part(part.as_uuid(), "") {
                Ok(e) => add(e.map(|e| e.copies).unwrap_or_default()),
                Err(missing) => return Err(text!("sensor-part-unresolved", missing.join(", "))),
            }
        }
        if let (Some(fill), Some(terminal)) = (cmd.fill, cmd.terminal) {
            add(self.cell_copies(
                Some(terminal.as_uuid()),
                &[fill.as_uuid()],
                page.map(|p| p.as_uuid()),
            ));
        }
        for part in [cmd.actuator, cmd.speed_part, cmd.sensor_part]
            .into_iter()
            .flatten()
        {
            if let (Some(g), Some((def, _))) = (grid, self.drive_part_def(&q, part.as_uuid()))
                && let Some((symbol, true)) = box_symbol(&q, def, Some(g))
                && let Ok(v) = serde_json::to_value(LibDocument::Symbol(symbol))
            {
                add(vec![v]);
            }
        }
        Ok(copies)
    }

    /// The `valve.drive` the Drive card sends (rule 12): `cmd` with the library documents it needs as its `copies`,
    /// among them, for a line whose push-in port asks a tube size the project holds no tube part of (rule 10), the
    /// first library tube part of that outer diameter in the Tube list's order.
    ///
    /// # Errors
    ///
    /// A part whose definitions no library holds, in words.
    pub fn drive_command(&mut self, mut cmd: DriveValve) -> Result<AnyCommand, crate::Text> {
        cmd.copies = self.drive_copies(&cmd)?;
        let needs: Vec<i64> = match self.preview(&cmd) {
            Ok(p) => {
                let q = Q::new(p.candidate());
                p.created()
                    .iter()
                    .filter(|k| k.0 == Kind::Connection)
                    .filter_map(|k| {
                        let line: Id<Connection> = k.1.cast();
                        let held = match &q.connections().get(line)?.kind {
                            ew_schema::ConnectionKind::Fluid(f) => f.tube.part.is_some(),
                            _ => true,
                        };
                        (!held).then(|| drive_column::push_in_need(&q, line)).flatten()
                    })
                    .map(|od| od.0)
                    .collect()
            }
            Err(_) => Vec::new(),
        };
        if !needs.is_empty() {
            let offers = self.tube_offers();
            let mut seen: BTreeSet<String> = cmd
                .copies
                .iter()
                .map(|d| d.get("id").map(Value::to_string).unwrap_or_default())
                .collect();
            for od in needs {
                if let Some(offer) = offers.iter().find(|o| !o.held && o.od == Some(od)) {
                    for d in &offer.copies {
                        if seen.insert(d.get("id").map(Value::to_string).unwrap_or_default()) {
                            cmd.copies.push(d.clone());
                        }
                    }
                }
            }
        }
        AnyCommand::of(&cmd).map_err(|_| text!("sensor-position-unread"))
    }

    /// Whether `device` is a directional valve, one a column is driven from: its main function has a working port.
    pub fn is_drive_valve(&self, device: Uuid) -> bool {
        let q = self.query();
        let main = *q.get::<ew_derive::MainFunction>(Id::from_uuid(device));
        main.is_some_and(|main| {
            q.get::<ew_derive::FunctionCps>(main).iter().any(|c| {
                matches!(
                    c.port_role,
                    Some(ew_schema::FluidPortRole::Working4 | ew_schema::FluidPortRole::Working2)
                )
            })
        })
    }

    /// Where valve `valve` stands on a valve terminal: the terminal, the module and the position; `None` for a
    /// stand-alone valve.
    pub fn drive_place(&self, valve: Uuid) -> Option<(Uuid, Uuid, u32)> {
        let q = self.query();
        let id = Id::from_uuid(valve);
        let device = q.devices().get(id)?;
        let (module, position) = (device.parent?, device.position?);
        let terminal = *ew_derive::parent_chain(&q, id).last()?;
        Some((terminal.as_uuid(), module.as_uuid(), position))
    }

    /// Why valve `valve` drives no new column (`valve.drive`'s `drive_blocker`): it drives an
    /// actuator already, or a tube leaves a working port; `None` where it can.
    pub fn drive_blocker(&self, valve: Uuid) -> Option<crate::Text> {
        ew_commands::commands::drive_blocker(&self.query(), Id::from_uuid(valve))
    }

    /// Why exhaust throttles cannot stand where `cmd` aims (rule 7), `valve.drive`'s refusal of them before an actuator
    /// is chosen: a valve on a terminal, a tube at an exhaust port; `None` where they can.
    pub fn drive_throttles_blocker(&mut self, cmd: &DriveValve) -> Option<crate::Text> {
        let mut aimed = DriveValve {
            valve: cmd.valve,
            terminal: cmd.terminal,
            module: cmd.module,
            position: cmd.position,
            fill: cmd.fill,
            speed: SpeedParam::ExhaustThrottles,
            ..DriveValve::default()
        };
        aimed.copies = self.drive_copies(&aimed).ok()?;
        match self.preview(&aimed) {
            Err(crate::CmdError::Rejected { text, .. }) if !CHOICE_REFUSALS.contains(&text.key()) => {
                Some(*text)
            }
            _ => None,
        }
    }

    /// The positions of valve terminal `terminal` in position order, each with what it holds and why no column can be
    /// drawn from it (rules 15 and 16): a valve's [`Self::drive_blocker`], a blanking plate.
    pub fn drive_positions(&self, terminal: Uuid) -> Vec<DrivePosition> {
        let q = self.query();
        ew_derive::terminal_cells(&q, Id::from_uuid(terminal))
            .iter()
            .map(|c| {
                let (valve, reason, blank) = match &c.slot {
                    ew_derive::ValveSlot::Valve { device, .. } => (
                        Some(*device),
                        ew_commands::commands::drive_blocker(&q, *device),
                        false,
                    ),
                    ew_derive::ValveSlot::Blank { .. } => {
                        let at = c.position.to_string();
                        let words = ew_derive::short_tag(&q, c.module);
                        (
                            None,
                            Some(ew_commands::text!("refusal-drive-blank", at, words)),
                            true,
                        )
                    }
                    ew_derive::ValveSlot::Empty => (None, None, false),
                };
                let (tag, function) = valve
                    .and_then(|v| Some((ew_derive::short_tag(&q, v), q.devices().get(v)?)))
                    .map(|(tag, d)| (tag, ew_derive::text_in(&d.function_text, None).to_owned()))
                    .unwrap_or_default();
                DrivePosition {
                    module: c.module.as_uuid(),
                    position: c.position,
                    valve: valve.map(|v| v.as_uuid()),
                    tag,
                    function,
                    blank,
                    reason,
                }
            })
            .collect()
    }

    /// The ghost of the column `cmd` makes (rules 13 and 15), on the page it stands on; `None` where no column can be
    /// drawn (the valve is drawn on no fluid page, or the rules cannot place it). Where the command makes the column,
    /// its preview `made`: every symbol and tube it makes, the sensors' marks among them, with the actuator's chip;
    /// where it refuses (`made` `None`), the column by the rules with what it would cross and its parts outside the
    /// drawing area; without an actuator, the frame of a column of the starter's 32/100 cylinder.
    pub fn drive_ghost(&mut self, cmd: &DriveValve, made: Option<&crate::Preview>) -> Option<DriveGhost> {
        if let Some(p) = made {
            return made_ghost(&Q::new(p.candidate()), p.created(), p.outcome().primary);
        }
        let mut cmd = cmd.clone();
        cmd.copies = self.drive_copies(&cmd).ok()?;
        // The model the column stands in: with the valve filled into an empty position.
        let model: Model = match (
            named_valve(&self.query(), &cmd),
            cmd.fill,
            cmd.terminal,
            cmd.position,
        ) {
            (None, Some(fill), Some(terminal), Some(position)) => {
                let fill_cmd = SetValveOccupancy {
                    module: cmd.module.unwrap_or(terminal),
                    position,
                    occupancy: OccupancyParam::Valve {
                        state: ValveStateParam::Used,
                        part: Some(fill),
                    },
                    copies: cmd.copies.clone(),
                };
                self.preview(&fill_cmd).ok()?.candidate().clone()
            }
            _ => self.world().model.clone(),
        };
        let q = Q::new(&model);
        let valve = named_valve(&q, &cmd)?;
        let frame = drive_column::valve_frame(&q, valve).ok()?;
        let page = frame.page;
        let grid = frame.grid;
        // A piece's symbol on the page's grid: the project's, else the starter's.
        let symbol_of = |part: Uuid| -> Option<(Id<SymbolDef>, SymbolDef, FnDef)> {
            let (id, def) = self.drive_part_def(&q, part)?;
            let (s, _) = box_symbol(&q, id, Some(grid))?;
            Some((s.id, s.item, def))
        };
        let frame_only = cmd.actuator.is_none();
        let actuator = match cmd.actuator {
            Some(a) => symbol_of(a.as_uuid())?,
            None => {
                let part = self
                    .library_parts()
                    .into_iter()
                    .find(|c| c.item.part_number.as_str() == FRAME_CYLINDER)?;
                symbol_of(part.id.as_uuid())?
            }
        };
        let speed = cmd.speed_part.and_then(|p| symbol_of(p.as_uuid()));
        let actuator_ports = drive_column::actuator_ports(&actuator.2);
        let speed_ports = speed
            .as_ref()
            .map(|s| drive_column::speed_ports(&s.2))
            .unwrap_or_default();
        let choice = ColumnChoice {
            actuator: ColumnSymbol {
                symbol: &actuator.1,
                ports: &actuator_ports,
            },
            extends: match cmd.extends {
                ExtendsParam::With14 => Extends::With14,
                ExtendsParam::With12 => Extends::With12,
            },
            speed: match (&speed, cmd.speed) {
                (None, _) | (_, SpeedParam::None) => Speed::None,
                (_, SpeedParam::FlowControls) => Speed::FlowControls,
                (_, SpeedParam::ExhaustThrottles) => Speed::ExhaustThrottles,
            },
            speed_symbol: speed.as_ref().map(|s| ColumnSymbol {
                symbol: &s.1,
                ports: &speed_ports,
            }),
        };
        let column = drive_column::drive_column(&frame, &choice).ok()?;
        let symbol = |piece: Piece| match piece {
            Piece::Actuator => Some(&actuator),
            Piece::Speed(_) => speed.as_ref(),
        };
        let shapes = drive_column::column_shapes(&column, |piece| symbol(piece).map(|s| s.1.clone()));
        let mut ghost = DriveGhost {
            page: page.as_uuid(),
            ..DriveGhost::default()
        };
        if frame_only {
            ghost.frame = shapes.iter().map(|s| s.rect()).reduce(Rect::union);
            return Some(ghost);
        }
        for p in &column.placed {
            if let Some((id, item, _)) = symbol(p.piece) {
                ghost.symbols.push(GhostSymbol {
                    outline: shape_of(&q, id.as_uuid(), item).outline.into(),
                    orient: crate::geometry::orient_index(p.orient),
                    at: pt(p.pos),
                });
            }
        }
        ghost.tubes = column
            .tubes
            .iter()
            .map(|t| t.route.iter().copied().map(pt).collect())
            .collect();
        // What it would cross, and its parts outside the drawing area.
        let mut leave: BTreeSet<Id<Device>> = ew_derive::parent_chain(&q, valve).into_iter().collect();
        leave.insert(valve);
        let items = drive_column::page_fit_items(&q, page, &leave, &BTreeSet::new());
        let area = drive_column::drawing_area(&q, page);
        match drive_column::column_fit(grid, column.row0, area, &shapes, &items) {
            Err(Misfit::Crosses(owners)) => {
                ghost.crossed = items
                    .iter()
                    .filter(|i| owners.contains(&i.owner))
                    .map(|i| i.shape.rect())
                    .collect();
            }
            Err(Misfit::Room { .. } | Misfit::Past { .. }) => {
                if let (Some(r), Some(area)) = (shapes.iter().map(|s| s.rect()).reduce(Rect::union), area) {
                    ghost.outside = outside(r, area);
                }
            }
            Ok(()) => {}
        }
        Some(ghost)
    }
}

/// The ghost of a column the command made in `q` (its `created` records, `primary` the actuator): its new symbols and
/// tubes on the page, and the actuator's chip.
fn made_ghost(q: &Q, created: &[ew_model::AnyKey], primary: Option<ew_model::AnyKey>) -> Option<DriveGhost> {
    let actuator: Id<Device> = primary.filter(|k| k.0 == Kind::Device)?.1.cast();
    let (rep, page) = drive_column::column_rep(q, actuator)?;
    let mut ghost = DriveGhost {
        page: page.as_uuid(),
        ..DriveGhost::default()
    };
    for k in created {
        match k.0 {
            Kind::Representation => {
                let Some(r) = q
                    .reps()
                    .get(k.1.cast::<Representation>())
                    .filter(|r| r.page == page)
                else {
                    continue;
                };
                let Some(symbol) = q.symbols().get(r.symbol) else {
                    continue;
                };
                ghost.symbols.push(GhostSymbol {
                    outline: shape_of(q, r.symbol.as_uuid(), &symbol.item).outline.into(),
                    orient: crate::geometry::orient_index(r.orient),
                    at: pt(r.pos),
                });
            }
            Kind::Connection => {
                if let Some(c) = q
                    .connections()
                    .get(k.1.cast::<Connection>())
                    .filter(|c| c.page == Some(page))
                {
                    ghost.tubes.push(c.route.iter().copied().map(pt).collect());
                }
            }
            _ => {}
        }
    }
    let r = q.reps().get(rep)?;
    let corner = q
        .symbols()
        .get(r.symbol)
        .and_then(|s| s.item.graphic_bounds())
        .and_then(|(lo, hi)| {
            let grid = ew_derive::page_grid(q, page);
            let a = ew_derive::rep_point(r, grid, lo)?;
            let b = ew_derive::rep_point(r, grid, hi)?;
            Some((a.x.0.min(b.x.0), a.y.0.min(b.y.0)))
        })
        .unwrap_or_else(|| pt(r.pos));
    let tag = ew_derive::short_tag(q, actuator);
    let function = q
        .devices()
        .get(actuator)
        .map(|d| ew_derive::text_in(&d.function_text, None).to_owned())
        .unwrap_or_default();
    let chip = if function.is_empty() {
        tag
    } else {
        format!("{tag} · {function}")
    };
    ghost.chip = Some((corner, chip));
    Some(ghost)
}
