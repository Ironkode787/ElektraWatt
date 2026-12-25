// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drive a cylinder in the window (doc 11 §7.1 rules 10, 13 and 15): the parts the Drive card offers
//! ([`Session::drive_offers`]), the `valve.drive` it sends with the library documents it needs
//! ([`Session::drive_command`]), its ghost on the page ([`Session::drive_ghost`]) and what its Details say it makes
//! ([`Session::drive_made`]).
//!
//! Not here: the column's rules (`ew_derive::drive_column`); the command (`valve.drive` of ew-commands); the card
//! (`shell/fluid/drive.rs` of ew-viewmodel).

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_derive::drive_column::{self, Misfit};
use ew_derive::{PageStructure, Q, StructureOf};
use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_schema::{
    Connection, ConnectionKind, Device, DeviceState, FnDef, Kind, LibDocument, LibRef, Page, Part, RepType,
    Representation, TemplateFn,
};
use ew_units::{Pt2, Rect};
use serde_json::Value;

use super::catalogue::fndef_of;
use super::shape::shape_of;
use crate::commands::DriveValve;
use crate::library_ops::symbol_to_bring;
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

/// Part `part` in words as the Drive card's lists show it: its description in the reader's language `lang` (else in
/// English, else in its first; [`ew_derive::text_in`]) and its part number, the number alone without a description.
fn part_words(part: &Part, lang: &str) -> String {
    let lang = lang.parse().ok();
    let number = part.part_number.as_str();
    match ew_derive::text_in(&part.description, lang.as_ref()) {
        "" => number.to_owned(),
        description => format!("{description} · {number}"),
    }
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
    /// Without an actuator chosen, the rectangle of the column of the first cylinder offered, drawn dashed alone.
    pub frame: Option<Rect>,
    /// The actuator's tag and function text ("-203M1 · Clamp 1") and the top-left corner of its symbol, where the
    /// command would make it; `None` for a column the command refuses.
    pub chip: Option<((i64, i64), String)>,
    /// What a column that does not fit would cross: each item's rectangle.
    pub crossed: Vec<Rect>,
    /// Its parts outside the drawing area.
    pub outside: Vec<Rect>,
}

/// A device a column adds, as the Drive card's Details name it: its tag, with the position a sensor is mounted at.
pub type MadeDevice = (String, Option<crate::Text>);

/// The devices of one part that a column adds.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MadeDevices {
    /// The part's number; `None` for devices without a part.
    pub number: Option<String>,
    /// The devices, in the order made.
    pub devices: Vec<MadeDevice>,
    /// Where they stand in the ports of another device without a tube (doc 11 §2.8 rule 19).
    pub mounted: Option<MadeJoint>,
}

/// How the devices of one part stand in the ports of another device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MadeJoint {
    /// Whether they are pushed in, not screwed in.
    pub pushed: bool,
    /// The tag of the device whose ports they go into: the actuator, a throttle's valve.
    pub on: String,
}

/// What a column makes and changes (rule 13), read from its preview's records: what the Drive card's Details say
/// before Apply.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct DriveMade {
    /// The devices it adds in the order made, grouped by their part.
    pub parts: Vec<MadeDevices>,
    /// What does not go together where one of them stands in a port ("The G1/8 thread of OWN-FCV-7 does not fit port A
    /// of EW-GEN-CYL-4 (G1/4)."): said before Apply and no refusal, since the part may be corrected afterwards.
    pub misfits: Vec<crate::Text>,
    /// The tubes it draws, a joint being none, grouped by their own tube part (its copy and number; `None` for the tube
    /// the project's default gives), with how many.
    pub tubes: Vec<(Option<(Uuid, String)>, usize)>,
    /// Where its actuator and the pieces that stand with it stand, where that is not the page's location: their tags in
    /// the order made and the location; `None` for the page's own.
    pub stands: Option<(Vec<String>, String)>,
    /// The valve it drives from, where Apply changes it: its tag, whether it becomes used, and the function text it
    /// carries, which goes (empty for none).
    pub valve: Option<(String, bool, String)>,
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
    /// The main template entry of part copy `part`, held by the project or a library's, with its FnDef: the embedded
    /// copy, else the starter's, else the library's.
    fn drive_part_def(&self, q: &Q, part: Uuid) -> Option<(TemplateFn, Id<FnDef>, FnDef)> {
        let item = q
            .parts()
            .get(Id::from_uuid(part))
            .map(|c| c.item.clone())
            .or_else(|| match self.libraries().resolve(&self.library_part_ref(part)?) {
                Ok(LibDocument::Part(c)) => Some(c.item),
                _ => None,
            })?;
        let entry = item.function_template.iter().find(|e| e.main)?;
        let (id, def) = self.fndef_by(q, &entry.fndef)?;
        Some((entry.clone(), id, def))
    }

    /// A FnDef by its reference: the embedded copy, else the starter's, else the library's.
    pub(crate) fn fndef_by(&self, q: &Q, r: &LibRef) -> Option<(Id<FnDef>, FnDef)> {
        fndef_of(q, r)
            .map(|c| (c.id, c.item.clone()))
            .or_else(|| match self.libraries().resolve(r) {
                Ok(LibDocument::Fndef(c)) => Some((c.id, c.item)),
                _ => None,
            })
    }

    /// The parts the Drive card offers for an actuator and a speed control (rule 15): the project's, then My parts' and
    /// the installed libraries', then the starter library's, each group by part number in natural order. The card
    /// puts the one used last first and heads the actuators by [`DriveKind`]. Each in words ([`part_words`]) in the
    /// reader's language `lang` (`nl-NL`).
    pub fn drive_offers(&self, lang: &str) -> Vec<DriveOffer> {
        let q = self.query();
        let starter = ew_schema::starter::LIBRARY;
        let mut out: Vec<(u8, String, DriveOffer)> = Vec::new();
        let mut seen: BTreeSet<Uuid> = BTreeSet::new();
        let mut push = |rank: u8, id: Uuid, part: &Part| {
            let Some(entry) = part.function_template.iter().find(|e| e.main) else {
                return;
            };
            let Some((kind, ports)) = self
                .fndef_by(&q, &entry.fndef)
                .and_then(|(_, d)| Some((DriveKind::of(&d)?, drive_column::actuator_ports(&d).len())))
            else {
                return;
            };
            if !seen.insert(id) {
                return;
            }
            out.push((
                rank,
                part.part_number.as_str().to_owned(),
                DriveOffer {
                    part: id,
                    kind,
                    words: part_words(part, lang),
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

    /// The valves the Drive card offers for an empty position, of the copies `valves`, held or a library's, in their
    /// order, each in words as [`Session::drive_offers`] gives its parts.
    pub fn drive_fills(&self, valves: &[Uuid], lang: &str) -> Vec<(Uuid, String)> {
        let q = self.query();
        let library = self.library_parts();
        let part = |id: Uuid| {
            (q.parts().get(Id::from_uuid(id)).map(|c| &c.item))
                .or_else(|| library.iter().find(|c| c.id.as_uuid() == id).map(|c| &c.item))
        };
        valves
            .iter()
            .filter_map(|v| Some((*v, part_words(part(*v)?, lang))))
            .collect()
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
        let parts = [
            cmd.fill,
            cmd.actuator,
            cmd.speed_part,
            cmd.plug_part,
            cmd.sensor_part,
        ];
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
        let symbols = self.symbols_at_hand(&q);
        for part in [cmd.actuator, cmd.speed_part, cmd.sensor_part]
            .into_iter()
            .flatten()
        {
            if let (Some(g), Some((entry, def, _))) = (grid, self.drive_part_def(&q, part.as_uuid()))
                && let Some(symbol) = symbol_to_bring(&q, &symbols, (Some(&entry), def), &RepType::Fluid, g)
                && let Ok(v) = serde_json::to_value(LibDocument::Symbol(symbol.clone()))
            {
                add(vec![v]);
            }
        }
        Ok(copies)
    }

    /// The `valve.drive` the Drive card sends (rule 12): `cmd` with the plug that fits the port it closes (doc 11 §8.4
    /// rule 7) and with the library documents it needs as its `copies`, among them, for a line whose push-in port asks a tube size the project holds no tube part of (rule 10), the
    /// first library tube part of that outer diameter in the Tube list's order.
    ///
    /// # Errors
    ///
    /// A part whose definitions no library holds, in words.
    pub fn drive_command(&mut self, mut cmd: DriveValve) -> Result<AnyCommand, crate::Text> {
        cmd.copies = self.drive_copies(&cmd)?;
        if cmd.plug_part.is_none()
            && let Ok(p) = self.preview(&cmd)
        {
            let ports: Vec<(Uuid, u16)> = (self.closed_by(&p).iter())
                .map(|c| (c.function.as_uuid(), c.idx))
                .collect();
            let plug = (self.close_ports(&ports).into_iter()).find_map(|c| c.closure?.part);
            if plug.is_some() {
                cmd.plug_part = plug;
                cmd.copies = self.drive_copies(&cmd)?;
            }
        }
        let needs: Vec<i64> = match self.preview(&cmd) {
            Ok(p) => {
                let q = Q::new(p.candidate());
                p.created()
                    .iter()
                    .filter(|k| k.0 == Kind::Connection)
                    .filter_map(|k| {
                        let line: Id<Connection> = k.1.cast();
                        let drawn = q.connections().get(line)?;
                        // A joint takes no tube part (doc 11 §2.8 rule 19).
                        let held = match &drawn.kind {
                            ew_schema::ConnectionKind::Fluid(f) => {
                                f.tube.part.is_some() || ew_derive::port_mounted(&q, drawn).is_some()
                            }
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

    /// The location the actuator of the column of `cmd` stands in while none is chosen (rule 20): the one a new actuator
    /// takes, `ew_derive::field_location` on the column's page and valve; an empty position's valve, not there yet,
    /// stands where its terminal stands. `None` in a project whose page and valve have no location either.
    pub fn drive_location(&self, cmd: &DriveValve) -> Option<Uuid> {
        let q = self.query();
        let valve = named_valve(&q, cmd).or(cmd.module).or(cmd.terminal);
        ew_derive::field_location(&q, column_page(&q, cmd)?, valve).map(|l| l.as_uuid())
    }

    /// Why valve `valve` drives no new column (`valve.drive`'s `drive_blocker`): it drives an
    /// actuator already, or a tube leaves a working port; `None` where it can.
    pub fn drive_blocker(&self, valve: Uuid) -> Option<crate::Text> {
        ew_commands::commands::drive_blocker(&self.query(), Id::from_uuid(valve))
    }

    /// Why exhaust throttles cannot stand where `cmd` aims (rule 7), `valve.drive`'s refusal of them
    /// (`throttles_blocker`): a valve on a terminal or an empty position of one, a tube at an exhaust port; `None` where
    /// they can.
    pub fn drive_throttles_blocker(&self, cmd: &DriveValve) -> Option<crate::Text> {
        let q = self.query();
        let valve = named_valve(&q, cmd);
        let empty = match (valve, cmd.terminal, cmd.position) {
            (None, Some(terminal), Some(p)) => Some((terminal, p)),
            _ => None,
        };
        ew_commands::commands::throttles_blocker(&q, valve, empty)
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
    /// drawn (the valve is drawn on no fluid page, the rules cannot place it, or no cylinder is offered for the frame).
    /// Where the command makes the column, its preview `made`: every symbol and tube it makes, the sensors' marks among
    /// them, with the actuator's chip. Where it refuses (`made` `None`), the command's sketch of it
    /// (`DriveValve::sketch`): the same records without a chip, with what the command's fit (`ColumnFit`) finds it
    /// crossing and its parts outside the drawing area; without an actuator, the frame of the column of the first
    /// cylinder the card offers.
    pub fn drive_ghost(&mut self, cmd: &DriveValve, made: Option<&crate::Preview>) -> Option<DriveGhost> {
        if let Some(p) = made {
            return made_ghost(&Q::new(p.candidate()), p.created(), p.outcome().primary);
        }
        // The command's sketch: the column made where it does not fit, measured by the command's own fit.
        let mut sketch = DriveValve {
            sketch: true,
            ..cmd.clone()
        };
        let frame_only = sketch.actuator.is_none();
        if frame_only {
            let first = self
                .drive_offers("en")
                .into_iter()
                .find(|o| o.kind == DriveKind::Cylinder)?;
            sketch.actuator = Some(Id::from_uuid(first.part));
        }
        sketch.copies = self.drive_copies(&sketch).ok()?;
        let p = self.preview(&sketch).ok()?;
        let q = Q::new(p.candidate());
        let mut ghost = made_ghost(&q, p.created(), p.outcome().primary)?;
        ghost.chip = None;
        let valve = named_valve(&q, &sketch)?;
        let tubes: Vec<Id<Connection>> = (p.created().iter())
            .filter(|k| k.0 == Kind::Connection)
            .map(|k| k.1.cast())
            .collect();
        let fit = drive_column::ColumnFit::of(&q, valve, &tubes)?;
        let whole = fit.shapes.iter().map(|s| s.rect()).reduce(Rect::union);
        if frame_only {
            return Some(DriveGhost {
                page: ghost.page,
                frame: whole,
                ..DriveGhost::default()
            });
        }
        match fit.misfit() {
            Err(Misfit::Crosses(owners)) => {
                ghost.crossed = (fit.items.iter())
                    .filter(|i| owners.contains(&i.owner))
                    .map(|i| i.shape.rect())
                    .collect();
            }
            Err(Misfit::Room { .. } | Misfit::Past { .. }) => {
                if let (Some(r), Some(area)) = (whole, fit.area) {
                    ghost.outside = outside(r, area);
                }
            }
            Ok(()) => {}
        }
        Some(ghost)
    }

    /// What the column of `cmd` makes and changes (rule 13), from its preview `made`: the devices and tubes it adds,
    /// and what becomes of its valve.
    pub fn drive_made(&self, cmd: &DriveValve, made: &crate::Preview) -> DriveMade {
        let now = self.query();
        let after = Q::new(made.candidate());
        let mut out = DriveMade::default();
        let mut groups: Vec<Option<Id<Part>>> = Vec::new();
        for k in made.created() {
            match k.0 {
                Kind::Device => {
                    let id = k.1.cast::<Device>();
                    let Some(d) = after.devices().get(id) else {
                        continue;
                    };
                    let part = d.own_part().map(|u| &u.part);
                    let at = ew_derive::mount_of(&after, id).and_then(|m| m.at);
                    let entry = (
                        ew_derive::short_tag(&after, id),
                        at.as_ref().map(ew_derive::text::sensor_position),
                    );
                    let copy = part.map(|p| p.copy);
                    match groups.iter().position(|g| *g == copy) {
                        Some(i) => out.parts[i].devices.push(entry),
                        None => {
                            let number = part
                                .and_then(|p| ew_derive::printed_part(&after, p))
                                .map(|c| c.item.part_number.as_str().to_owned());
                            groups.push(copy);
                            out.parts.push(MadeDevices {
                                number,
                                devices: vec![entry],
                                mounted: None,
                            });
                        }
                    }
                }
                Kind::Connection => {
                    let Some(drawn) = after.connections().get(k.1.cast::<Connection>()) else {
                        continue;
                    };
                    let ConnectionKind::Fluid(line) = &drawn.kind else {
                        continue;
                    };
                    if let Some(j) = ew_derive::port_mounted(&after, drawn) {
                        let goes = ew_derive::port_device(&after, j.end).and_then(|d| after.devices().get(d));
                        let copy = goes.and_then(|d| Some(d.own_part()?.part.copy));
                        if let Some(i) = groups.iter().position(|g| *g == copy) {
                            out.parts[i].mounted = Some(MadeJoint {
                                pushed: j.pushed,
                                on: ew_derive::port_device(&after, j.port)
                                    .map(|d| ew_derive::short_tag(&after, d))
                                    .unwrap_or_default(),
                            });
                        }
                        out.misfits.extend(joint_misfit_words(&after, j));
                        continue;
                    }
                    let tube = line.tube.part.as_ref().map(|p| {
                        let number = ew_derive::printed_part(&after, p)
                            .map(|c| c.item.part_number.as_str().to_owned())
                            .unwrap_or_default();
                        (p.copy.as_uuid(), number)
                    });
                    match out
                        .tubes
                        .iter_mut()
                        .find(|t| t.0.as_ref().map(|t| t.0) == tube.as_ref().map(|t| t.0))
                    {
                        Some(t) => t.1 += 1,
                        None => out.tubes.push((tube, 1)),
                    }
                }
                _ => {}
            }
        }
        let place = |d: Id<Device>| after.get::<StructureOf>(d).node(Aspect::Location);
        out.stands = (made.outcome().primary.map(|k| k.1.cast::<Device>())).and_then(|actuator| {
            let (_, page) = drive_column::column_rep(&after, actuator)?;
            let location = place(actuator)
                .filter(|l| after.get::<PageStructure>(page).node(Aspect::Location) != Some(*l))?;
            let tags = (made.created().iter())
                .filter(|k| k.0 == Kind::Device)
                .map(|k| k.1.cast::<Device>())
                .filter(|d| place(*d) == Some(location) && ew_derive::mount_of(&after, *d).is_none())
                .map(|d| ew_derive::short_tag(&after, d))
                .collect();
            Some((tags, ew_derive::layout::location_text(&after, location)))
        });
        let lang = ew_derive::print_language(&now);
        out.valve = named_valve(&now, cmd).and_then(|v| {
            let (was, is) = (now.devices().get(v)?, after.devices().get(v)?);
            let used = was.state != DeviceState::Used && is.state == DeviceState::Used;
            let text = if is.function_text.is_empty() {
                ew_derive::text_in(&was.function_text, lang.as_ref()).to_owned()
            } else {
                String::new()
            };
            (used || !text.is_empty()).then(|| (ew_derive::short_tag(&now, v), used, text))
        });
        out
    }
}

/// Why the end and the port of joint `j` do not fit, by what they are or by their sizes, naming both parts (doc 11 §2.8
/// rule 20).
fn joint_misfit_words(q: &Q, j: ew_derive::Joint) -> Option<crate::Text> {
    let end = |at: ew_derive::CpRef| ew_derive::port_end(q, at.function, &ew_derive::port_name(q, at));
    let (from, into) = (end(j.end), end(j.port));
    let misfit = ew_derive::joint_misfit(&from, &into)?;
    let part = |at: ew_derive::CpRef| {
        let device = q.devices().get(ew_derive::port_device(q, at)?)?;
        let part = ew_derive::printed_part(q, &device.own_part()?.part)?;
        Some(part.item.part_number.as_str().to_owned())
    };
    let (goes, on, port) = (part(j.end)?, part(j.port)?, ew_derive::port_name(q, j.port));
    let (a, b) = match misfit {
        ew_derive::JointMisfit::Size(a, b) => (a.measure(), b.measure()),
        ew_derive::JointMisfit::Kind => {
            let goes = match ew_derive::end_form(&from) {
                "stem" => text!("drive-end-stem", goes),
                _ => text!("drive-end-external", goes),
            };
            let into = match ew_derive::end_form(&into) {
                "push_in" => text!("drive-port-push-in", port, on),
                "barb" => text!("drive-port-barb", port, on),
                _ => text!("drive-port-internal", port, on),
            };
            return Some(text!("drive-misfit-kind", goes, into));
        }
    };
    Some(if j.pushed {
        text!("drive-misfit-stem", a, goes, port, on, b)
    } else {
        text!("drive-misfit-thread", a, goes, port, on, b)
    })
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
