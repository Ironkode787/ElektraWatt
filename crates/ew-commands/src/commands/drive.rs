// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `valve.drive` (`DriveValve`, doc 11 §7.1 rules 12 and 19): a movement drawn in one step above its valve, from the
//! records a person draws by hand.

use ew_derive::drive_column::{
    AreaSide, ColumnChoice, ColumnFit, ColumnMisfit, ColumnSymbol, ColumnTexts, ColumnTube, Extends,
    FitOwner, FrameMisfit, Misfit, Piece, Speed, TubeEnd, facing,
};
use ew_derive::{PortEnd, Q};
use ew_ids::{Id, v5};
use ew_l10n::{Text, TextArg};
use ew_mltext::MlText;
use ew_schema::{
    Connection, ConnectionKind, Device, DeviceLink, DeviceLinkKind, DeviceState, Dir4, Extra, FluidPortRole,
    FnDef, Function, Kind, LibCopy, Page, Part, PartRef, Representation, SensorPosition, Slot,
    StructureAssignment, StructureNode, SymbolDef, TubeSpec,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::common::{EndpointParam, KindName};
use crate::commands::fluid::{ClosePort, ClosureKindParam, ClosureParam, OccupancyParam, ValveStateParam};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use crate::words;

/// The working port that drives the actuator's port A (`extends`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub enum ExtendsParam {
    /// Port 4, which solenoid 14 pressurises.
    #[default]
    #[serde(rename = "14")]
    With14,
    /// Port 2: the actuator mirrored.
    #[serde(rename = "12")]
    With12,
}

/// The speed control of the column (`speed`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpeedParam {
    /// None.
    #[default]
    None,
    /// One-way flow controls in both working lines.
    FlowControls,
    /// Throttles at exhaust ports 3 and 5 of a stand-alone valve.
    ExhaustThrottles,
}

/// `valve.drive` (`DriveValve`, doc 11 §7.1 rule 12): the column of a movement above its valve, in one undo step,
/// made of what a person draws by hand.
///
/// The valve is `valve`, or position `position` of `terminal` (of its `module`), filled with `fill` when it is empty.
/// In one transaction: the valve on the position (as `valve.set_occupancy` puts it); a spare valve set used, its function
/// text gone (a used valve carries none); the actuator made from `actuator` as `device.place` makes a device from its
/// part, its main symbol placed by the column's rules (`ew_derive::drive_column`); the speed control's devices
/// (`speed` with `speed_part`); a single-acting actuator's other working port plugged with `plug_part` (as
/// `fluid.port.close`; absent, without a part); the tubes
/// (as `connection.draw` draws a fluid line, with a tube part where a push-in port asks one, rule 10); the sensors at
/// `sensors` made from `sensor_part` (as `sensor.add`); the actuator's function text and duty (`function`, `cycles`,
/// `load`, as `fields.set` writes them). The actuator and its flow controls stand in `location` (absent: the location a
/// new actuator takes, `ew_derive::field_location`), exhaust throttles in the valve's, each stored where it differs from
/// the page's (rule 20). `copies` are the library documents to embed first. The column must fit where it
/// stands (rule 11): inside the drawing area, crossing nothing of the page, measured by `ColumnFit` after the
/// normalisers, its texts as the page prints them.
///
/// Refused, whole and in words (rule 19): a valve that drives already or has a tube at a working port; a valve drawn on
/// no fluid page, without a working port or turned so that its working ports do not point up; an actuator part missing,
/// of another kind, with other than one or two ports a valve drives, or with two on a valve with one working port;
/// exhaust throttles on a terminal's valve or at an exhaust port with a tube; a speed part missing or of another kind; a
/// blanking plate or an empty position without a valve; a column that does not fit. Outcome: the actuator.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DriveValve {
    /// The valve, a stand-alone one or one on a terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub valve: Option<Id<Device>>,
    /// The valve terminal whose position drives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub terminal: Option<Id<Device>>,
    /// The module the position is on; absent: the terminal itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub module: Option<Id<Device>>,
    /// The position, 1-based.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    /// The valve part an empty position is filled with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub fill: Option<Id<Part>>,
    /// The actuator's part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub actuator: Option<Id<Part>>,
    /// The working port that drives port A.
    #[serde(default)]
    pub extends: ExtendsParam,
    /// The speed control.
    #[serde(default)]
    pub speed: SpeedParam,
    /// The flow controls' or the throttles' part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub speed_part: Option<Id<Part>>,
    /// The part of the plug in a single-acting actuator's other working port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub plug_part: Option<Id<Part>>,
    /// The sensors' positions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sensors: Vec<SensorPosition>,
    /// The sensors' part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub sensor_part: Option<Id<Part>>,
    /// The location the actuator and its flow controls stand in; absent: the one a new actuator takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub location: Option<Id<StructureNode>>,
    /// The actuator's function text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    /// The duty's cycles per minute, a number or its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycles: Option<Value>,
    /// The duty's load in newtons, a number or its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<Value>,
    /// The library documents to embed first (`lib/` JSON form).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// A sketch, never a parameter: the column is made where it does not fit, so that the Drive card's ghost draws it
    /// from the records the command makes and outlines what `ColumnFit` finds it crossing (rule 15). Only a preview
    /// takes it; the command a person applies is read from its parameters, without it.
    #[serde(skip)]
    #[schemars(skip)]
    pub sketch: bool,
}

/// A part chosen for a piece of the column: its copy, the template entry its main function comes from, its FnDef and
/// the symbol that draws it on the valve's page, and its ports.
struct Chosen {
    part: Id<Part>,
    template: u16,
    symbol: Id<SymbolDef>,
    item: SymbolDef,
    ports: Vec<u16>,
    /// What each of `ports` is by the part's data (doc 11 §2.8).
    ends: Vec<PortEnd>,
}

/// A part copy's main template entry and its FnDef copy, where the project holds it.
type MainDef = (u16, Option<std::sync::Arc<LibCopy<FnDef>>>);

/// The main template entry of a part copy and its FnDef copy, where the project holds it.
pub(super) fn main_def(tx: &TxBuilder<'_>, part: Id<Part>) -> Result<MainDef, CmdError> {
    let copy = tx.require::<LibCopy<Part>>(part)?;
    let Some((i, entry)) = copy
        .item
        .function_template
        .iter()
        .enumerate()
        .find(|(_, e)| e.main)
    else {
        return Ok((0, None));
    };
    let id: Id<FnDef> = ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
    let template = u16::try_from(i).map_err(|_| CmdError::internal("a template beyond u16"))?;
    Ok((template, tx.get::<LibCopy<FnDef>>(id)))
}

/// The symbol that draws entry `template` of `part`, of FnDef `def`, on `page`, with its item.
fn page_symbol(
    tx: &TxBuilder<'_>,
    (part, template): (Id<Part>, u16),
    def: Id<FnDef>,
    page: Id<Page>,
) -> Option<(Id<SymbolDef>, SymbolDef)> {
    let part = tx.get::<LibCopy<Part>>(part)?;
    let entry = part.item.function_template.get(usize::from(template));
    let id = crate::commands::assembly::cell_symbol(tx, entry, def, page)?;
    Some((id, tx.get::<LibCopy<SymbolDef>>(id)?.item.clone()))
}

/// The way ports point, in words.
fn dir_words(d: &Dir4) -> Text {
    match d {
        Dir4::Left => text!("refusal-words-dir-left"),
        Dir4::Right => text!("refusal-words-dir-right"),
        Dir4::Down => text!("refusal-words-dir-down"),
        _ => text!("refusal-words-dir-other"),
    }
}

/// The transaction's state as the derivation reads it.
fn planned(tx: &mut TxBuilder<'_>) -> Result<ew_model::Model, CmdError> {
    Ok(tx.planning_model()?.clone())
}

impl DriveValve {
    /// The valve that drives: `valve`, or the valve at the position, made from `fill` on an empty one.
    fn valve(&self, tx: &mut TxBuilder<'_>) -> Result<Id<Device>, CmdError> {
        if let Some(v) = self.valve {
            tx.require::<Device>(v)?;
            return Ok(v);
        }
        let (Some(terminal), Some(p)) = (self.terminal, self.position) else {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/valve",
                text!("refusal-params-no-target"),
            ));
        };
        let module = self.module.unwrap_or(terminal);
        tx.require::<Device>(module)?;
        crate::commands::fluid::refuse_position(tx, module, p)?;
        match crate::commands::fluid::child_at(tx, module, p)? {
            Some(plate) if crate::commands::fluid::is_plate(&plate) => tx.reject(text!(
                "refusal-drive-blank",
                p.to_string(),
                words::device(tx, module)
            )),
            Some(valve) => Ok(valve.id),
            None => {
                let Some(part) = self.fill else {
                    return tx.reject(text!(
                        "refusal-drive-no-valve",
                        p.to_string(),
                        words::device(tx, module)
                    ));
                };
                // As the terminal's own Fill puts a valve on a position: named by N-FL-2, seated in its cell.
                let out = crate::commands::SetValveOccupancy {
                    module,
                    position: p,
                    occupancy: OccupancyParam::Valve {
                        state: ValveStateParam::Used,
                        part: Some(part),
                        part_variant: None,
                    },
                    copies: Vec::new(),
                }
                .run(tx)?;
                for n in out.notices {
                    tx.notice(n);
                }
                out.primary
                    .map(|k| k.1.cast::<Device>())
                    .filter(|d| *d != module)
                    .ok_or_else(|| CmdError::internal("a filled position holds no valve"))
            }
        }
    }

    /// The actuator's part, checked (rule 19): chosen, an actuator, with one or two ports a valve drives, drawn by a
    /// symbol on the page.
    fn actuator(&self, tx: &TxBuilder<'_>, page: Id<Page>) -> Result<Chosen, CmdError> {
        let Some(part) = self.actuator else {
            return tx.reject(text!("refusal-drive-no-actuator"));
        };
        let (template, def) = main_def(tx, part)?;
        let Some(def) = def.filter(|d| ew_derive::is_actuator_def(&d.item)) else {
            return tx.reject(text!("refusal-drive-not-actuator", words::part(tx, part)));
        };
        let ports = ew_derive::drive_column::actuator_ports(&def.item);
        if !(1..=2).contains(&ports.len()) {
            return tx.reject(text!(
                "refusal-drive-port-count",
                words::part(tx, part),
                ports.len().to_string()
            ));
        }
        let Some((symbol, item)) = page_symbol(tx, (part, template), def.id, page) else {
            return tx.reject(text!("refusal-drive-no-symbol", words::part(tx, part)));
        };
        let copy = tx.require::<LibCopy<Part>>(part)?;
        let end = |idx: &u16| ew_derive::part_port_end(&copy.item, &def.item, *idx);
        Ok(Chosen {
            part,
            template,
            symbol,
            item,
            ends: ports.iter().map(end).collect(),
            ports,
        })
    }

    /// The speed control's part, checked (rule 19): chosen, of the kind its speed takes, drawn by a symbol on the page.
    fn speed_part(&self, tx: &TxBuilder<'_>, page: Id<Page>) -> Result<Option<Chosen>, CmdError> {
        let throttles = match self.speed {
            SpeedParam::None => return Ok(None),
            SpeedParam::FlowControls => false,
            SpeedParam::ExhaustThrottles => true,
        };
        let Some(part) = self.speed_part else {
            return tx.reject(if throttles {
                text!("refusal-drive-no-throttle")
            } else {
                text!("refusal-drive-no-flow-control")
            });
        };
        let (template, def) = main_def(tx, part)?;
        let kind = if throttles { "Throttle" } else { "OneWay" };
        let Some(def) =
            def.filter(|d| d.item.category.0.as_str() == "FlowControl" && d.item.category.1.as_str() == kind)
        else {
            let named = words::part(tx, part);
            return tx.reject(if throttles {
                text!("refusal-drive-not-throttle", named)
            } else {
                text!("refusal-drive-not-flow-control", named)
            });
        };
        let Some((symbol, item)) = page_symbol(tx, (part, template), def.id, page) else {
            return tx.reject(text!("refusal-drive-no-symbol", words::part(tx, part)));
        };
        let copy = tx.require::<LibCopy<Part>>(part)?;
        let end = |idx: u16| (idx, ew_derive::part_port_end(&copy.item, &def.item, idx));
        let ports = ew_derive::drive_column::speed_ports(&def.item);
        let (ports, ends) = facing(ports.into_iter().map(end).collect()).into_iter().unzip();
        Ok(Some(Chosen {
            part,
            template,
            symbol,
            item,
            ports,
            ends,
        }))
    }
}

/// Why valve `valve` drives no new column, whatever is chosen (rule 19), on `q`: it drives an actuator already, or a
/// tube leaves one of its working ports (4 first); `None` where it can. The command refuses by it, and the window greys
/// Drive a cylinder… by it (rule 14).
pub fn drive_blocker(q: &Q, valve: Id<Device>) -> Option<Text> {
    let tag = |d: Id<Device>| ew_derive::short_tag(q, d);
    if let Some(driven) = ew_derive::tracked_target(q, valve) {
        return Some(text!("refusal-drive-drives", tag(valve), tag(driven)));
    }
    let main = (*q.get::<ew_derive::MainFunction>(valve))?;
    let cps = q.get::<ew_derive::FunctionCps>(main);
    for role in [FluidPortRole::Working4, FluidPortRole::Working2] {
        let tubed = cps
            .iter()
            .filter(|c| c.port_role.as_ref() == Some(&role))
            .find(|c| {
                q.idx()
                    .connections_at_cp(main, c.idx)
                    .filter_map(|id| q.connections().get(id))
                    .any(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
            });
        if let Some(c) = tubed {
            return Some(text!(
                "refusal-drive-working-tube",
                c.designation.clone(),
                tag(valve)
            ));
        }
    }
    None
}

/// Why exhaust throttles cannot stand on valve `valve` (rule 7), on `q`, whatever else is chosen: a valve on a valve
/// terminal exhausts through its galleries, as one put on the empty position `empty` (its terminal and position) will;
/// a tube leaves one of its exhaust ports (3 first). `None` where they can. The command refuses by it, and the Drive
/// card greys Exhaust throttles by it (rule 15).
pub fn throttles_blocker(q: &Q, valve: Option<Id<Device>>, empty: Option<(Id<Device>, u32)>) -> Option<Text> {
    let tag = |d: Id<Device>| ew_derive::short_tag(q, d);
    let terminal = match (valve, empty) {
        (_, Some((terminal, p))) => Some((
            text!("refusal-words-drive-position", p.to_string()).into(),
            terminal,
        )),
        (Some(v), None) => (q.devices().get(v)?.parent.is_some())
            .then(|| ew_derive::parent_chain(q, v).last().copied())
            .flatten()
            .map(|t| (TextArg::from(tag(v)), t)),
        (None, None) => None,
    };
    if let Some((named, terminal)) = terminal {
        return Some(text!("refusal-drive-throttles-terminal", named, tag(terminal)));
    }
    let valve = valve?;
    let main = (*q.get::<ew_derive::MainFunction>(valve))?;
    let cps = q.get::<ew_derive::FunctionCps>(main);
    for role in [FluidPortRole::Exhaust3, FluidPortRole::Exhaust5] {
        let tubed = (cps.iter())
            .filter(|c| c.port_role.as_ref() == Some(&role))
            .find(|c| {
                (q.idx().connections_at_cp(main, c.idx))
                    .filter_map(|id| q.connections().get(id))
                    .any(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
            });
        if let Some(c) = tubed {
            return Some(text!(
                "refusal-drive-exhaust-tube",
                c.designation.clone(),
                tag(valve)
            ));
        }
    }
    None
}

/// The valve's own refusals (rule 19): those of [`drive_blocker`], then with exhaust throttles those of
/// [`throttles_blocker`].
fn refuse_valve(tx: &TxBuilder<'_>, q: &Q, cmd: &DriveValve, valve: Id<Device>) -> Result<(), CmdError> {
    if let Some(text) = drive_blocker(q, valve) {
        return tx.reject(text);
    }
    if cmd.speed == SpeedParam::ExhaustThrottles
        && let Some(text) = throttles_blocker(q, Some(valve), None)
    {
        return tx.reject(text);
    }
    Ok(())
}

/// The valve in words by its tag on `q`, the transaction's state: a valve the command put on an empty position has
/// no tag in the base model, and is named as its terminal names it (`-201K1-Q4`, not `-Q4`).
fn valve_words(tx: &TxBuilder<'_>, q: &Q, valve: Id<Device>) -> TextArg {
    let tag = ew_derive::short_tag(q, valve);
    if tag.is_empty() {
        words::device(tx, valve)
    } else {
        TextArg::Plain(tag)
    }
}

/// The refusal of a column the rules cannot draw from `valve` (rule 19).
fn misfit_words(
    tx: &TxBuilder<'_>,
    q: &Q,
    valve: Id<Device>,
    actuator: Id<Part>,
    m: &ColumnMisfit,
) -> Result<(), CmdError> {
    match m {
        ColumnMisfit::NoWorkingPort => {
            tx.reject(text!("refusal-drive-no-working-port", valve_words(tx, q, valve)))
        }
        ColumnMisfit::NotUpright(d) => tx.reject(text!(
            "refusal-drive-not-upright",
            valve_words(tx, q, valve),
            dir_words(d)
        )),
        ColumnMisfit::PortCount(n) => tx.reject(text!(
            "refusal-drive-port-count",
            words::part(tx, actuator),
            n.to_string()
        )),
        ColumnMisfit::OneWorkingPort => tx.reject(text!(
            "refusal-drive-one-working-port",
            valve_words(tx, q, valve),
            words::part(tx, actuator)
        )),
        ColumnMisfit::Overflow => tx.reject(text!("refusal-device-place-out-of-range")),
    }
}

/// A crossed thing of the page in words: a device by its tag, a tube by its number, a free text.
fn crossed_words(tx: &TxBuilder<'_>, q: &Q, owner: FitOwner) -> TextArg {
    match owner {
        FitOwner::Device(d) => words::device(tx, d),
        FitOwner::Tube(c) => {
            let tag = ew_derive::tube_tag(q, c);
            if tag.is_empty() {
                text!("refusal-words-drive-tube-untagged").into()
            } else {
                text!("refusal-words-drive-tube", tag).into()
            }
        }
        FitOwner::Text => text!("refusal-words-drive-text").into(),
    }
}

/// The refusal of a column that does not fit (rule 11).
fn fit_words(tx: &TxBuilder<'_>, q: &Q, valve: Id<Device>, m: Misfit) -> Result<(), CmdError> {
    let v = valve_words(tx, q, valve);
    match m {
        Misfit::Room { needs, leaves } => {
            let (needs, leaves) = (needs.to_string(), leaves.to_string());
            tx.reject(if tx.get::<Device>(valve).is_some_and(|d| d.parent.is_some()) {
                text!("refusal-drive-room", v, needs, leaves)
            } else {
                text!("refusal-drive-room-valve", v, needs, leaves)
            })
        }
        Misfit::Past { side, steps } => {
            let n = steps.to_string();
            tx.reject(match (side, steps == 1) {
                (AreaSide::Left, true) => text!("refusal-drive-past-left-one", v),
                (AreaSide::Left, false) => text!("refusal-drive-past-left-many", v, n),
                (AreaSide::Right, true) => text!("refusal-drive-past-right-one", v),
                (AreaSide::Right, false) => text!("refusal-drive-past-right-many", v, n),
                (AreaSide::Bottom, true) => text!("refusal-drive-past-bottom-one", v),
                (AreaSide::Bottom, false) => text!("refusal-drive-past-bottom-many", v, n),
            })
        }
        Misfit::Crosses(owners) => {
            let crossed = owners.into_iter().map(|o| crossed_words(tx, q, o)).collect();
            tx.reject(text!("refusal-drive-crosses", v, words::and_list(crossed)))
        }
    }
}

/// The tube part a line takes (rule 10): none (Default), unless an end is a push-in port whose size the line's default
/// tube does not fit (`push_in_need`); then the project's first tube part of that outer diameter in the Tube list's
/// order (by inner diameter, then part number), else none. The window embeds a library's tube of that size first.
fn push_in_tube(q: &Q, line: Id<Connection>) -> Option<Id<Part>> {
    let wanted = ew_derive::drive_column::push_in_need(q, line)?;
    let mut tubes: Vec<(Option<ew_units::Nm>, String, Id<Part>)> = q
        .parts()
        .iter()
        .filter_map(|(id, p)| {
            let tube = p.item.sections.fluid.as_ref()?.tube.as_ref()?;
            (tube.od == Some(wanted)).then(|| (tube.id, p.item.part_number.as_str().to_owned(), id))
        })
        .collect();
    tubes.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| ew_mltext::natural_cmp(&a.1, &b.1)));
    tubes.first().map(|t| t.2)
}

impl Command for DriveValve {
    const NAME: &'static str = "valve.drive";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        crate::commands::assign::embed_closure(Self::NAME, tx, &self.copies)?;
        let valve = self.valve(tx)?;
        let model = planned(tx)?;
        let q = Q::new(&model);
        let frame = match ew_derive::drive_column::valve_frame(&q, valve) {
            Ok(f) => f,
            Err(FrameMisfit::NotDrawn) => {
                return tx.reject(text!("refusal-drive-not-drawn", valve_words(tx, &q, valve)));
            }
        };
        if !frame.has_working_port() {
            return tx.reject(text!("refusal-drive-no-working-port", valve_words(tx, &q, valve)));
        }
        let f = (*q.get::<ew_derive::MainFunction>(valve))
            .ok_or_else(|| CmdError::internal("a drawn valve without a main function"))?;
        refuse_valve(tx, &q, self, valve)?;
        let page = frame.page;
        let actuator = self.actuator(tx, page)?;
        let speed = self.speed_part(tx, page)?;
        if !self.sensors.is_empty() {
            match self.sensor_part {
                Some(part) => crate::commands::sensor::check_mountable(tx, part)?,
                None => return tx.reject(text!("refusal-drive-no-sensor-part")),
            }
        }
        let duty: Vec<(&str, Option<ew_units::Dec3>)> = [("cycles", &self.cycles), ("load", &self.load)]
            .into_iter()
            .filter_map(|(m, v)| Some((m, v.as_ref()?)))
            .map(|(m, v)| {
                crate::commands::duty::duty_value(m, v)
                    .map(|d| (m, d))
                    .map_err(|text| CmdError::invalid_params(Self::NAME, format!("/{m}"), text))
            })
            .collect::<Result<_, _>>()?;
        // Doc 11 §2.8 rule 18: the speed control's port stands in the port it faces, a flow control's in the
        // actuator's, a throttle's in the valve's exhaust port.
        let faced = || match self.speed {
            SpeedParam::ExhaustThrottles => (q.get::<ew_derive::FunctionCps>(f).iter())
                .filter(|c| {
                    matches!(
                        c.port_role,
                        Some(FluidPortRole::Exhaust3 | FluidPortRole::Exhaust5)
                    )
                })
                .map(|c| ew_derive::port_end(&q, f, &c.designation))
                .collect(),
            _ => actuator.ends.clone(),
        };
        let joint = (speed.as_ref())
            .and_then(|s| s.ends.first())
            .is_some_and(PortEnd::goes_in)
            && !faced().iter().any(PortEnd::goes_in);
        let choice = ColumnChoice {
            joint,
            actuator: ColumnSymbol {
                symbol: &actuator.item,
                ports: &actuator.ports,
            },
            extends: match self.extends {
                ExtendsParam::With14 => Extends::With14,
                ExtendsParam::With12 => Extends::With12,
            },
            speed: match self.speed {
                SpeedParam::None => Speed::None,
                SpeedParam::FlowControls => Speed::FlowControls,
                SpeedParam::ExhaustThrottles => Speed::ExhaustThrottles,
            },
            speed_symbol: speed.as_ref().map(|s| ColumnSymbol {
                symbol: &s.item,
                ports: &s.ports,
            }),
        };
        // Rule 20: where the pieces stand.
        crate::commands::structure_box::check_structure_assignment(
            tx,
            Self::NAME,
            "",
            &StructureAssignment {
                location: self.location.map(Slot::Node),
                ..StructureAssignment::default()
            },
        )?;
        let field = (self.location).or_else(|| ew_derive::field_location(&q, page, Some(valve)));
        let at_valve = q
            .get::<ew_derive::StructureOf>(valve)
            .node(ew_rds::Aspect::Location);
        let texts = ColumnTexts::of(&q, page);
        let column = match ew_derive::drive_column::drive_column(&frame, &choice, &texts) {
            Ok(c) => c,
            Err(m) => return misfit_words(tx, &q, valve, actuator.part, &m).map(|()| Outcome::default()),
        };
        drop(q);

        // The valve is used, as Set as used sets it, and its own function text goes: a used valve carries
        // none (doc 10 §3.4), its output prints the actuator's.
        let was = tx.require::<Device>(valve)?;
        if was.state != DeviceState::Used || !was.function_text.is_empty() {
            tx.update::<Device>(valve, |d| {
                d.state = DeviceState::Used;
                d.function_text = MlText::default();
            })?;
        }

        // The pieces, each a device made from its part.
        let mut made: Vec<(Piece, Id<Function>, Id<Representation>)> = Vec::new();
        for p in &column.placed {
            let chosen = match p.piece {
                Piece::Actuator => &actuator,
                Piece::Speed(_) => speed
                    .as_ref()
                    .ok_or_else(|| CmdError::internal("a speed piece without its part"))?,
            };
            let copy = tx.require::<LibCopy<Part>>(chosen.part)?;
            let letter = crate::commands::plc::part_letter(tx, &copy.item)?;
            let place = crate::commands::PlaceSymbol {
                page,
                symbol: chosen.symbol,
                pos: p.pos,
                orient: p.orient,
                rep_type: None,
                variant: 0,
                target: crate::commands::PlaceTarget::FromPart {
                    part: chosen.part,
                    template: chosen.template,
                    letter,
                    part_variant: None,
                    device: None,
                },
                connect: Vec::new(),
                copies: Vec::new(),
                into: None,
                replace: false,
            };
            let out = place.run(tx)?;
            for n in out.notices {
                tx.notice(n);
            }
            let rep: Id<Representation> = out
                .primary
                .map(|k| k.1.cast())
                .ok_or_else(|| CmdError::internal("a placed symbol without its representation"))?;
            let function = *tx
                .require::<Representation>(rep)?
                .functions
                .first()
                .ok_or_else(|| CmdError::internal("a placed symbol draws no function"))?;
            let device = (tx.require::<Function>(function)?.device)
                .ok_or_else(|| CmdError::internal("a placed piece has no device"))?;
            let on_valve = p.piece != Piece::Actuator && self.speed == SpeedParam::ExhaustThrottles;
            super::device::stand_in(tx, device, if on_valve { at_valve } else { field })?;
            made.push((p.piece, function, rep));
        }
        let function_of = |piece: Piece| made.iter().find(|m| m.0 == piece).map(|m| m.1);
        let act_fn = function_of(Piece::Actuator).ok_or_else(|| CmdError::internal("no actuator placed"))?;
        let device_of = |tx: &TxBuilder<'_>, f: Id<Function>| tx.get::<Function>(f).and_then(|f| f.device);
        let act = device_of(tx, act_fn).ok_or_else(|| CmdError::internal("the actuator has no device"))?;

        // Rule 8: the other working port of a single-acting actuator is plugged; one that is closed already keeps what
        // closes it.
        let open = |idx: u16| {
            (tx.get::<Function>(f))
                .and_then(|x| x.cp_overrides.get(&idx)?.closure.clone())
                .is_none()
        };
        if let Some(idx) = column.plug.filter(|idx| open(*idx)) {
            ClosePort {
                function: f,
                idx,
                closure: Some(ClosureParam {
                    kind: ClosureKindParam::Plug,
                    part: self.plug_part,
                }),
                copies: Vec::new(),
            }
            .run(tx)?;
        }

        // The tubes and then the joints, as the Tube tool draws a fluid line.
        let end = |e: TubeEnd| -> Result<EndpointParam, CmdError> {
            let (function, idx) = match e {
                TubeEnd::Valve(idx) => (f, idx),
                TubeEnd::Piece(piece, idx) => (
                    function_of(piece).ok_or_else(|| CmdError::internal("a tube to a piece not placed"))?,
                    idx,
                ),
            };
            Ok(EndpointParam::Cp { function, idx })
        };
        let mut tubes: Vec<Id<Connection>> = Vec::new();
        let mut joints: Vec<Option<ew_derive::Joint>> = Vec::new();
        for t in &column.tubes {
            let (line, joint) = crate::commands::Connect {
                a: end(t.a)?,
                b: end(t.b)?,
                page: Some(page),
                route: t.route.clone(),
                kind: ConnectionKind::Fluid(Box::default()),
                computed: false,
                dot: false,
                copies: Vec::new(),
            }
            .draw(tx)?;
            tubes.push(line);
            joints.push(joint);
        }
        // Rule 10: a push-in port whose size the default tube does not fit takes a tube part of its size, and the other
        // stretch of its line takes it too: behind a flow control the tube to the actuator runs between threaded ports.
        // A joint takes none.
        let model = planned(tx)?;
        let q = Q::new(&model);
        let asked: Vec<Option<Id<Part>>> = (tubes.iter().zip(&joints))
            .map(|(t, joint)| joint.is_none().then(|| push_in_tube(&q, *t)).flatten())
            .collect();
        let via = |t: &ColumnTube| {
            [t.a, t.b].into_iter().find_map(|e| match e {
                TubeEnd::Piece(Piece::Speed(i), _) => Some(i),
                _ => None,
            })
        };
        let sized: Vec<(Id<Connection>, Id<Part>)> = column
            .tubes
            .iter()
            .zip(&tubes)
            .zip(&asked)
            .zip(&joints)
            .filter(|(_, joint)| joint.is_none())
            .filter_map(|(((t, id), part), _)| {
                let line = || {
                    let through = via(t)?;
                    (column.tubes.iter().zip(&asked))
                        .find_map(|(other, p)| (via(other) == Some(through)).then_some(*p).flatten())
                };
                let own = ew_derive::drive_column::push_in_need(&q, *id);
                Some((*id, part.or_else(|| own.is_none().then(line).flatten())?))
            })
            .collect();
        drop(q);
        for (t, part) in sized {
            tx.update::<Connection>(t, |c| {
                if let ConnectionKind::Fluid(line) = &mut c.kind {
                    line.tube = TubeSpec {
                        part: Some(PartRef::new(part)),
                        ..TubeSpec::default()
                    };
                }
            })?;
        }

        // The valve's drives link, as N-FL-4 adds it to the tubes just drawn: made here, the toast's "driven by" is the
        // one sentence that says it (N-FL-4 finds it made and says nothing).
        tx.insert(DeviceLink {
            id: Id::from_uuid(v5::drives_link_id(valve.as_uuid(), act.as_uuid())),
            v: 1,
            from: valve,
            to: act,
            kind: DeviceLinkKind::Drives,
            at: None,
            source_ref: None,
            extra: Extra::new(),
        })?;

        // The actuator's function text and duty.
        if let Some(text) = self.function.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            crate::commands::SetFields::of(
                KindName::Device,
                vec![act.cast()],
                "function_text",
                &MlText::neutral(text),
            )?
            .run(tx)?;
        }
        for (member, v) in duty {
            crate::commands::duty::write_duty(tx, act, member, v)?;
        }

        // The toast, before the sensors' own notice.
        let speed_count = made.iter().filter(|m| matches!(m.0, Piece::Speed(_))).count();
        let tube_count = joints.iter().filter(|j| j.is_none()).count();
        // Whether every device of the speed control stands in a port, and whether it is pushed in there.
        let mounted = (speed_count > 0 && joints.iter().flatten().count() == speed_count)
            .then(|| joints.iter().flatten().any(|j| j.pushed));
        let (sensors, speed) = (self.sensors.len(), self.speed);
        tx.notice_named(move |tx| {
            let mut with: Vec<Text> = Vec::new();
            let n = |n: usize| n.to_string();
            match (speed, speed_count) {
                (_, 0) | (SpeedParam::None, _) => {}
                (SpeedParam::FlowControls, 1) => with.push(match mounted {
                    None => text!("notice-drive-flow-controls-one"),
                    Some(false) => text!("notice-drive-flow-controls-screwed-one"),
                    Some(true) => text!("notice-drive-flow-controls-pushed-one"),
                }),
                (SpeedParam::FlowControls, c) => with.push(match mounted {
                    None => text!("notice-drive-flow-controls-many", n(c)),
                    Some(false) => text!("notice-drive-flow-controls-screwed-many", n(c)),
                    Some(true) => text!("notice-drive-flow-controls-pushed-many", n(c)),
                }),
                (SpeedParam::ExhaustThrottles, 1) => with.push(match mounted {
                    None => text!("notice-drive-throttles-one"),
                    Some(false) => text!("notice-drive-throttles-screwed-one"),
                    Some(true) => text!("notice-drive-throttles-pushed-one"),
                }),
                (SpeedParam::ExhaustThrottles, c) => with.push(match mounted {
                    None => text!("notice-drive-throttles-many", n(c)),
                    Some(false) => text!("notice-drive-throttles-screwed-many", n(c)),
                    Some(true) => text!("notice-drive-throttles-pushed-many", n(c)),
                }),
            }
            match sensors {
                0 => {}
                1 => with.push(text!("notice-drive-sensors-one")),
                c => with.push(text!("notice-drive-sensors-many", n(c))),
            }
            with.push(if tube_count == 1 {
                text!("notice-drive-tubes-one")
            } else {
                text!("notice-drive-tubes-many", n(tube_count))
            });
            let with = with.into_iter().map(TextArg::from).collect();
            Some(text!(
                "notice-drive-added",
                words::device(tx, act),
                words::device(tx, valve),
                words::and_list(with)
            ))
        });

        // The sensors, as `sensor.add` adds them.
        if let (false, Some(part)) = (self.sensors.is_empty(), self.sensor_part) {
            let out = crate::commands::AddSensors {
                actuators: vec![act],
                at: self.sensors.clone(),
                part,
                copies: Vec::new(),
            }
            .run(tx)?;
            for n in out.notices {
                tx.notice(n);
            }
        }

        // Rule 11: the column fits where it stands, its texts as the page will print them (a sketch for the card's
        // ghost is made where it does not).
        crate::normalise::Normaliser::run(&crate::normalise::TubeTags, tx)?;
        crate::normalise::Normaliser::run(&crate::normalise::OnlineNumbering, tx)?;
        // Rule 9: each piece's tag, numbered now, and the actuator's function text where the column puts them, before
        // the sensors' marks are placed beyond the actuator's texts.
        let model = planned(tx)?;
        let q = Q::new(&model);
        let places: Vec<(Id<Representation>, Vec<ew_schema::SlotOverride>)> = made
            .iter()
            .filter_map(|(piece, function, rep)| {
                let (symbol, drawn) = ew_derive::drawn(&q, q.reps().get(*rep)?)?;
                let device = q.functions().get(*function)?.device?;
                let actuator = *piece == Piece::Actuator;
                let overrides =
                    ew_derive::drive_column::piece_text_places(&q, &frame, &drawn, &symbol, device, actuator);
                Some((*rep, overrides))
            })
            .collect();
        drop(q);
        for (rep, overrides) in places {
            tx.update::<Representation>(rep, |r| {
                for o in overrides {
                    r.text_slots.insert(o);
                }
            })?;
        }
        crate::normalise::Normaliser::run(&crate::normalise::SensorMarks, tx)?;
        let model = planned(tx)?;
        let q = Q::new(&model);
        if !self.sketch
            && let Some(Err(m)) = ColumnFit::of(&q, valve, &tubes).map(|fit| fit.misfit())
        {
            return fit_words(tx, &q, valve, m).map(|()| Outcome::default());
        }
        Ok(Outcome::primary((Kind::Device, act.cast())))
    }
}
