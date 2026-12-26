// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid commands (doc 11 §4.3): `valve.set_occupancy` (`SetValveOccupancy`), `fluid.port.close`
//! (`ClosePort`), `fluid.medium.edit` (`EditMedium`), `fluid.medium.define` (`DefineMedium`), `fluid.tube.set`
//! (`SetTube`) and `fluid.length.set` (`SetLength`).

use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_model::FluidPortClass;
use ew_schema::{
    Channel, ClosureKind, ColourSpec, Connection, ConnectionKind, ContactKind, CpOverride, Device,
    DeviceAspects, DeviceKind, DeviceState, Discipline, Endpoint, Extra, FnDef, FnRole, Function,
    FunctionKind, Kind, LengthSource, LibCopy, LineKindTube, Medium, MediumDef, Part, PartRef, PartUse,
    PortClosure, TagScheme, TagSpec, TempRange, TubeSpec,
};
use ew_units::{Dec3, Nm};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::assembly::views_of;
use crate::commands::assign::embed_closure;
use crate::commands::connection::cp_fluid_class;
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{Dec3S, IdentS, MlTextS, NmS, UuidS};
use crate::tx::TxBuilder;
use ew_l10n::{Text, TextArg};

/// The state of a valve set by [`SetValveOccupancy`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValveStateParam {
    /// In use.
    Used,
    /// Spare.
    Spare,
    /// Reserved.
    Reserved,
    /// Not fitted.
    NotFitted,
}

impl ValveStateParam {
    fn state(self) -> DeviceState {
        match self {
            ValveStateParam::Used => DeviceState::Used,
            ValveStateParam::Spare => DeviceState::Spare,
            ValveStateParam::Reserved => DeviceState::Reserved,
            ValveStateParam::NotFitted => DeviceState::NotFitted,
        }
    }
}

/// What a valve position holds after [`SetValveOccupancy`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OccupancyParam {
    /// A valve in a state; `part` is required when the position holds no valve.
    Valve {
        /// The valve's state.
        state: ValveStateParam,
        /// The valve part's copy ID.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<UuidS>")]
        part: Option<Id<Part>>,
        /// The variant of the valve's part it takes (its key; doc 07 §2.5). Absent: a valve made here or one that takes
        /// another part has the part's own numbers, a valve that has the part already keeps its variant.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<IdentS>")]
        part_variant: Option<Ident>,
    },
    /// A blanking plate, with its part when given.
    Blank {
        /// The plate's part copy ID.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<UuidS>")]
        part: Option<Id<Part>>,
    },
    /// Nothing.
    Empty,
}

/// `valve.set_occupancy` (`SetValveOccupancy`, doc 11 §4.3): what one valve position of a module holds.
///
/// A module is a device whose part (`plc_module.part_use`, else the first part use with `plc.positions`) has a
/// solenoid-position map; its positions are 1 … `plc.positions.count`. `copies` embeds library documents first, as
/// `part.assign` does.
/// - *valve:* a valve at the position takes the state (a `part` other than its own is refused); a blanking plate there
///   is removed, and on a position without a valve a valve is made as `valve.add` makes it (`part` required): the
///   child `{tag: child scheme, letter Q, counter = position, parts: [part]}` in the state, whose functions come from
///   the part (N-FL-1). With `part_variant` the valve has that variant of its part.
/// - *blank:* a valve at the position is removed with its delete plan (functions, representations, the connections
///   at its CPs, its `drives` links; channels bound to its coils are unbound), with notices; a plate there takes the
///   given part, the old part's template functions replaced by the new part's; otherwise a child `{kind: blanking_plate, tag: child scheme, letter Q, counter = position, parts:
///   [part]?}` is made, with the part's template functions when a part is given.
/// - *empty:* the child at the position is removed as above.
///
/// Refused as a row of `valve.set_positions`, its range form, is refused
/// (`crate::commands::valve_terminal::refuse_row`): a device without valve positions; a position outside them; a valve
/// part that is no valve for a terminal. A valve put on a terminal drawn as its positions without a symbol for its cell
/// stands there undrawn, with a notice. Interactive, one undo step. Outcome: the child at the position, else the module.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetValveOccupancy {
    /// The module (sub-base).
    #[schemars(with = "UuidS")]
    pub module: Id<Device>,
    /// The position, 1-based.
    pub position: u32,
    /// What the position holds.
    pub occupancy: OccupancyParam,
    /// The library documents to embed (`lib/` JSON form); may be empty when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

/// The count of positions of a module or valve terminal as the transaction holds it (`ew_derive::position_count`,
/// doc 11 §3.2 rule 1); `None` for a device without.
pub(crate) fn count_in(tx: &TxBuilder<'_>, module: &Device) -> Option<ew_derive::PositionCount> {
    ew_derive::position_count(module, |i| {
        module
            .parts
            .get(i)
            .and_then(|u| tx.get::<LibCopy<Part>>(u.part.copy))
            .map(|c| ew_derive::PartPositions::of(&c.item))
            .unwrap_or_default()
    })
}

/// The refusal of position `p` of `module` where `holder` has that number and holds no valve position (a supply plate, a
/// device without a valve function: `ew_derive::ValveSlots` lists it nowhere); `None` where it holds it, and on a device
/// without valve positions. The views show the position empty, so the words say which row of the device to clear.
pub(crate) fn numbered_only(
    tx: &mut TxBuilder<'_>,
    module: Id<Device>,
    holder: Id<Device>,
    p: u32,
) -> Result<Option<Text>, CmdError> {
    let positions = tx.get::<Device>(module).and_then(|m| count_in(tx, &m)).is_some();
    // Gone, or a module in the row of modules: its number is no position's.
    let in_row = tx.get::<Device>(holder).map(|d| ew_derive::in_module_row(&d));
    if !positions || in_row != Some(false) {
        return Ok(None);
    }
    let slots = views_of(tx, module)?.get::<ew_derive::ValveSlots>(module);
    Ok((!slots.numbered().any(|(_, c)| c == holder)).then(|| {
        text!(
            "refusal-valve-position-numbered",
            p.to_string(),
            crate::words::device(tx, module),
            crate::words::device(tx, holder)
        )
    }))
}

/// The child of `module` that holds valve position `position` (`ew_derive::ValveSlots`): a valve or a blanking plate, of
/// two the lower ID. No other device does, so no command that sets a position replaces one.
pub(crate) fn child_at(
    tx: &mut TxBuilder<'_>,
    module: Id<Device>,
    position: u32,
) -> Result<Option<Arc<Device>>, CmdError> {
    let slots = views_of(tx, module)?.get::<ew_derive::ValveSlots>(module);
    Ok(slots.holder(position).and_then(|c| tx.get::<Device>(c)))
}

/// Removes a child of a module with its delete plan, with its notices.
pub(crate) fn remove_child(
    tx: &mut TxBuilder<'_>,
    child: &Device,
    position: u32,
    module: Id<Device>,
) -> Result<(), CmdError> {
    let name = crate::words::device(tx, child.id);
    let module_name = crate::words::device(tx, module);
    let functions = tx.functions_of_device(child.id);
    let mut lines: Vec<Id<Connection>> = functions
        .iter()
        .flat_map(|f| tx.connections_of_function(*f))
        .filter(|c| {
            tx.get::<Connection>(*c)
                .is_some_and(|c| matches!(c.kind, ConnectionKind::Fluid(_)))
        })
        .collect();
    lines.sort();
    lines.dedup();
    let mut bound: Vec<Id<Channel>> = Vec::new();
    for f in &functions {
        for ch in tx.iter::<Channel>() {
            if matches!(ch.binding, Some(Endpoint::Cp(bf, _)) if bf == *f) {
                bound.push(ch.id);
            }
        }
    }
    bound.sort();
    bound.dedup();
    let unbound: Vec<Text> = bound.iter().map(|c| crate::words::channel(tx, *c)).collect();
    tx.delete((Kind::Device, child.id.cast()))?;
    tx.notice(match lines.len() {
        0 => text!(
            "notice-fluid-removed",
            name.clone(),
            position.to_string(),
            module_name.clone()
        ),
        k => text!(
            "notice-fluid-removed-lines",
            name.clone(),
            position.to_string(),
            module_name.clone(),
            k.to_string()
        ),
    });
    for c in unbound {
        tx.notice(text!("notice-fluid-coil-unbound", c, name.clone()));
    }
    Ok(())
}

/// Whether a child that holds a position ([`child_at`]) is a blanking plate, not a valve.
pub(crate) fn is_plate(d: &Device) -> bool {
    d.kind == Some(DeviceKind::BlankingPlate)
}

fn part_use(part: Id<Part>) -> PartUse {
    PartUse {
        part: PartRef {
            copy: part,
            variant: None,
            extra: Extra::new(),
        },
        qty: Dec3::ONE,
        added: None,
        extra: Extra::new(),
    }
}

/// A child of a module at a position, in the tag scheme of `valve.add`. Refused where a device that is neither a valve
/// nor a blanking plate has the number: the program deletes or changes none for a position.
fn new_child(
    tx: &mut TxBuilder<'_>,
    module: Id<Device>,
    position: u32,
    kind: Option<DeviceKind>,
    parts: Vec<PartUse>,
    state: DeviceState,
) -> Result<Id<Device>, CmdError> {
    for c in tx.children_of(module) {
        if tx.get::<Device>(c).is_some_and(|d| d.position == Some(position))
            && let Some(why) = numbered_only(tx, module, c, position)?
        {
            return tx.reject(why);
        }
    }
    let id: Id<Device> = tx.mint();
    tx.insert(Device {
        id,
        v: 1,
        tag: TagSpec {
            scheme: TagScheme::Child,
            ..TagSpec::new("Q".parse().expect("`Q` is an identifier"), Some(position))
        },
        kind,
        parent: Some(module),
        position: Some(position),
        structure: Default::default(),
        parts,
        accessory_choices: Vec::new(),
        function_text: MlText::default(),
        process_tag: None,
        tech_data: Default::default(),
        state,
        source_ref: None,
        aspects: DeviceAspects::default(),
        gland: None,
        duty: None,
        extra: Extra::new(),
    })?;
    Ok(id)
}

/// The template functions of a blanking plate's part (ID `v5(device, template_index)`, ADR-0004 amendment 2).
fn plate_functions(tx: &mut TxBuilder<'_>, plate: Id<Device>, part: Id<Part>) -> Result<(), CmdError> {
    let copy = tx.require::<LibCopy<Part>>(part)?;
    for (i, e) in copy.item.function_template.iter().enumerate() {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(e.fndef.library.as_uuid(), e.fndef.item.as_uuid());
        let Some(fndef) = tx.get::<LibCopy<FnDef>>(def) else {
            return tx.reject(text!(
                "refusal-part-entry-fndef-missing",
                i.to_string(),
                copy.item.part_number.as_str()
            ));
        };
        let kind = if fndef.item.contact_kind == ContactKind::BlackBox {
            FunctionKind::BlackBox
        } else {
            FunctionKind::Normal
        };
        let index = u32::try_from(i).unwrap_or(u32::MAX);
        tx.insert(Function {
            id: ew_ids::v5::template_function_id(plate, index),
            v: 1,
            device: Some(plate),
            def,
            role: if e.main { FnRole::Main } else { FnRole::Aux },
            kind,
            cp_overrides: Default::default(),
            source_ref: None,
            template_entry: u16::try_from(i).ok(),
            bus_port: None,
            added: None,
            extra: Extra::new(),
        })?;
    }
    Ok(())
}

impl Command for SetValveOccupancy {
    const NAME: &'static str = "valve.set_occupancy";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        embed_closure(Self::NAME, tx, &self.copies)?;
        let p = self.position;
        crate::commands::valve_terminal::refuse_row(tx, self.module, p, &self.occupancy)?;
        let child = set_position(tx, self.module, p, &self.occupancy, false)?;
        crate::commands::valve_terminal::seat_with_room(tx, self.module, None)?;
        let primary = child.unwrap_or(self.module);
        Ok(Outcome::primary((Kind::Device, primary.cast())))
    }
}

/// Refuses a position that `module` does not have: a device without valve positions, a position outside 1 … its count
/// (doc 11 §3.2 rule 1).
pub(crate) fn refuse_position(tx: &mut TxBuilder<'_>, module: Id<Device>, p: u32) -> Result<(), CmdError> {
    let device = tx.require::<Device>(module)?;
    let module_name = crate::words::device(tx, module);
    let Some(n) = count_in(tx, &device).map(|c| c.own) else {
        return tx.reject(text!("refusal-valve-no-positions", module_name));
    };
    if p == 0 || p > u32::from(n) {
        return tx.reject(text!(
            "refusal-valve-no-position",
            module_name,
            n.to_string(),
            p.to_string()
        ));
    }
    Ok(())
}

/// What position `p` of `module` holds after `occupancy`, as `valve.set_occupancy` sets it (doc 11 §4.3); the child at
/// the position after it, if any. With `in_place` (a row of `valve.set_positions`, doc 10 §3.7): a valve whose part is
/// another takes the new part in place as `part.assign` gives it (its tag, tubes and bindings stay), and a state for a
/// position without a valve leaves it as it is. The caller has refused a position the module lacks
/// ([`refuse_position`]) and seats the valves afterwards.
pub(crate) fn set_position(
    tx: &mut TxBuilder<'_>,
    module: Id<Device>,
    p: u32,
    occupancy: &OccupancyParam,
    in_place: bool,
) -> Result<Option<Id<Device>>, CmdError> {
    let module_name = crate::words::device(tx, module);
    let held = child_at(tx, module, p)?;
    let child = match occupancy {
        OccupancyParam::Valve { part: None, .. } if in_place && held.as_ref().is_none_or(|h| is_plate(h)) => {
            held.map(|h| h.id)
        }
        OccupancyParam::Valve {
            state,
            part,
            part_variant,
        } => {
            let valve = match held {
                Some(h) if !is_plate(&h) => Some(h),
                Some(plate) => {
                    remove_child(tx, &plate, p, module)?;
                    None
                }
                None => None,
            };
            match valve {
                Some(v) => {
                    let own = v.own_part().map(|u| u.part.copy);
                    if let Some(part) = part.filter(|part| Some(*part) != own) {
                        tx.require::<LibCopy<Part>>(part)?;
                        if !in_place {
                            let name = crate::words::device(tx, v.id);
                            return tx.reject(text!(
                                "refusal-valve-position-holds",
                                p.to_string(),
                                module_name,
                                name
                            ));
                        }
                        // The part chosen is the one ordered: clear the old part's variant before `part.assign` so it
                        // neither carries over onto a part that shares the key nor emits a variant-lost notice when the
                        // new part lacks it.
                        if part_variant.is_none() {
                            tx.update::<Device>(v.id, |d| {
                                if let Some(own) = d.parts.iter_mut().find(|u| u.added.is_none()) {
                                    own.part.variant = None;
                                }
                            })?;
                        }
                        let assign = crate::commands::assign::AssignPart {
                            devices: vec![v.id],
                            part,
                            copies: Vec::new(),
                            mode: crate::commands::assign::AssignModeParam::Replace,
                            from: None,
                            added: None,
                            qty: None,
                            variant: part_variant.clone(),
                            on_rail: crate::commands::assign::OnRail::default(),
                            take_off: Vec::new(),
                        };
                        let out = assign.run(tx)?;
                        for n in out.notices {
                            tx.notice(n);
                        }
                    } else if let Some(own) = own {
                        crate::commands::device::give_device_variant(tx, v.id, own, part_variant.as_ref())?;
                    }
                    let state = state.state();
                    tx.update::<Device>(v.id, |d| d.state = state)?;
                    Some(v.id)
                }
                None => {
                    let Some(part) = part else {
                        return tx.reject(text!("refusal-valve-position-empty", p.to_string(), module_name));
                    };
                    let copy = tx.require::<LibCopy<Part>>(*part)?;
                    crate::commands::assembly::refuse_on_position(tx, &copy)?;
                    let made = new_child(tx, module, p, None, vec![part_use(*part)], state.state())?;
                    crate::commands::device::give_device_variant(tx, made, *part, part_variant.as_ref())?;
                    Some(made)
                }
            }
        }
        OccupancyParam::Blank { part } => {
            if let Some(part) = part {
                tx.require::<LibCopy<Part>>(*part)?;
            }
            match held {
                Some(plate) if is_plate(&plate) => {
                    if let Some(part) = part
                        && plate.own_part().map(|u| u.part.copy) != Some(*part)
                    {
                        // The template functions follow the part, the old part's going.
                        let old: Vec<_> = tx
                            .functions_of_device(plate.id)
                            .into_iter()
                            .filter(|f| tx.get::<Function>(*f).is_some_and(|f| f.template_entry.is_some()))
                            .map(|f| (Kind::Function, f.cast()))
                            .collect();
                        tx.delete_many(&old)?;
                        tx.update::<Device>(plate.id, |d| d.parts = vec![part_use(*part)])?;
                        plate_functions(tx, plate.id, *part)?;
                    }
                    Some(plate.id)
                }
                other => {
                    if let Some(valve) = other {
                        remove_child(tx, &valve, p, module)?;
                    }
                    let parts = part.map(part_use).into_iter().collect();
                    let plate = new_child(
                        tx,
                        module,
                        p,
                        Some(DeviceKind::BlankingPlate),
                        parts,
                        DeviceState::default(),
                    )?;
                    if let Some(part) = part {
                        plate_functions(tx, plate, *part)?;
                    }
                    Some(plate)
                }
            }
        }
        OccupancyParam::Empty => {
            if let Some(h) = held {
                remove_child(tx, &h, p, module)?;
            }
            None
        }
    };
    Ok(child)
}

/// The closure of [`ClosePort`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClosureParam {
    /// Plug, silencer or blanked.
    pub kind: ClosureKindParam,
    /// The plug's or silencer's part copy ID; optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub part: Option<Id<Part>>,
}

/// The kind of a [`ClosureParam`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClosureKindParam {
    /// A plug.
    Plug,
    /// A silencer.
    Silencer,
    /// Blanked.
    Blanked,
}

/// `fluid.port.close` (`ClosePort`, doc 11 §4.3, FR-FLU-028): closes a fluid port with a plug, a
/// silencer or a blanking (`CpOverride.closure`), or opens it again without `closure`.
///
/// A closed port is exempt from EW-FL-001, and a tube drawn to it opens it ([`crate::normalise::PortOpening`]). `copies`
/// embeds library documents first, as `part.assign` does. Refused: a CP that is no fluid port; a fluid port with a fluid line (when
/// closing); a part copy the project does not hold (`NotFound`). Opening a port whose override then holds nothing
/// else removes the override. Interactive, one undo step. Outcome: the function.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClosePort {
    /// The function.
    #[schemars(with = "UuidS")]
    pub function: Id<Function>,
    /// The CP index.
    pub idx: u16,
    /// The closure; absent opens the port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure: Option<ClosureParam>,
    /// The library documents to embed (`lib/` JSON form); may be empty when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

impl Command for ClosePort {
    const NAME: &'static str = "fluid.port.close";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        crate::commands::assign::embed_closure(Self::NAME, tx, &self.copies)?;
        tx.require::<Function>(self.function)?;
        let (f, idx) = (self.function, self.idx);
        if !matches!(cp_fluid_class(tx, f, idx), FluidPortClass::Fluid(_)) {
            return tx.reject(text!(
                "refusal-connection-not-fluid-port",
                crate::words::cp(tx, f, idx)
            ));
        }
        let closure = match &self.closure {
            Some(c) => {
                if let Some(part) = c.part {
                    tx.require::<LibCopy<Part>>(part)?;
                }
                let lined = tx
                    .connections_at(ew_model::EndpointKey::Cp(f, idx))
                    .into_iter()
                    .filter_map(|c| tx.get::<Connection>(c))
                    .any(|c| matches!(c.kind, ConnectionKind::Fluid(_)));
                if lined {
                    return tx.reject(text!("refusal-fluid-port-has-line", crate::words::cp(tx, f, idx)));
                }
                Some(PortClosure {
                    kind: match c.kind {
                        ClosureKindParam::Plug => ClosureKind::Plug,
                        ClosureKindParam::Silencer => ClosureKind::Silencer,
                        ClosureKindParam::Blanked => ClosureKind::Blanked,
                    },
                    part: c.part.map(PartRef::new),
                    extra: Extra::new(),
                })
            }
            None => None,
        };
        set_closures(tx, f, vec![(idx, closure)])?;
        Ok(Outcome::primary((Kind::Function, f.cast())))
    }
}

/// Sets what closes ports of function `f`, `None`: nothing; an override left without a member goes.
pub(super) fn set_closures(
    tx: &mut TxBuilder<'_>,
    f: Id<Function>,
    closures: Vec<(u16, Option<PortClosure>)>,
) -> Result<(), CmdError> {
    tx.update::<Function>(f, |func| {
        let mut overrides: Vec<CpOverride> = func.cp_overrides.iter().cloned().collect();
        for (idx, closure) in closures {
            match overrides.iter_mut().find(|o| o.idx == idx) {
                Some(o) => o.closure = closure,
                None if closure.is_some() => overrides.push(CpOverride {
                    idx,
                    designation: None,
                    alias: None,
                    description: None,
                    unused: false,
                    closure,
                    by_program: false,
                    extra: Extra::new(),
                }),
                None => {}
            }
        }
        overrides.retain(|o| {
            o.designation.is_some()
                || o.alias.is_some()
                || o.description.is_some()
                || o.unused
                || o.closure.is_some()
                || !o.extra.is_empty()
        });
        func.cp_overrides = ew_schema::KeyedList::from_vec(overrides).expect("one override per CP");
    })
}

/// A fluid line in words: "-201U3-Q1:2 → -203Q1:A" by its ends.
pub(super) fn line_words(tx: &TxBuilder<'_>, c: &Connection) -> Text {
    let end = |e: &Endpoint| -> TextArg {
        match e {
            Endpoint::Cp(f, idx) => crate::words::cp(tx, *f, *idx).into(),
            Endpoint::Junction(j) => crate::words::junction(tx, *j).into(),
            _ => text!("refusal-words-connection-end").into(),
        }
    };
    text!("refusal-words-connection", end(&c.a), end(&c.b))
}

/// Checks a tube specification against FI-05 (doc 11 §4.1): diameters larger than zero, the outer larger than the
/// inner, a pressure rating of zero or more; refused in words.
pub(crate) fn check_tube(tx: &TxBuilder<'_>, spec: &TubeSpec) -> Result<(), CmdError> {
    for d in [spec.od, spec.id].into_iter().flatten() {
        if d.0 <= 0 {
            return tx.reject(text!(
                "refusal-tube-diameter-positive",
                ew_l10n::TextArg::Measured(ew_derive::mm_micro(d))
            ));
        }
    }
    if let (Some(od), Some(id)) = (spec.od, spec.id)
        && od <= id
    {
        return tx.reject(text!(
            "refusal-tube-diameters",
            ew_l10n::TextArg::Measured(ew_derive::mm_micro(od)),
            ew_l10n::TextArg::Measured(ew_derive::mm_micro(id))
        ));
    }
    if let Some(p) = spec.p_rating
        && p < Dec3::ZERO
    {
        return tx.reject(text!(
            "refusal-tube-rating-negative",
            ew_l10n::TextArg::Measured(p.to_string())
        ));
    }
    if let Some(part) = &spec.part {
        tx.require::<LibCopy<Part>>(part.copy)?;
    }
    Ok(())
}

/// Checks what a project medium is called and what it is: a name, and a discipline a tube has; refused in words.
pub(crate) fn check_medium(
    tx: &TxBuilder<'_>,
    name: &MlText,
    discipline: &Discipline,
) -> Result<(), CmdError> {
    if name.is_empty() {
        return tx.reject(text!("refusal-medium-name-required"));
    }
    if !matches!(
        discipline,
        Discipline::Pneumatic | Discipline::Vacuum | Discipline::Hydraulic
    ) {
        return tx.reject(text!("refusal-medium-discipline"));
    }
    Ok(())
}

/// The values of a project medium ([`EditMedium`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MediumParam {
    /// The name ("compressed air 6 bar").
    #[schemars(with = "MlTextS")]
    pub name: MlText,
    /// The ISO 1219-2 medium letter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub code: Option<Ident>,
    /// Pneumatic (the default), vacuum or hydraulic.
    #[serde(default = "pneumatic")]
    pub discipline: Discipline,
    /// The nominal pressure (bar, gauge).
    #[schemars(with = "Dec3S")]
    pub p_nom: Dec3,
    /// The quality class per ISO 8573-1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub quality: Option<Ident>,
    /// The temperature range (°C).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_range: Option<TempRange>,
    /// The colour of its tubes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ColourSpec>,
    /// The default tube of its lines.
    #[serde(default, skip_serializing_if = "TubeSpec::is_empty")]
    pub default_tube: TubeSpec,
    /// The default tube of the lines of a kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_kind_tubes: Vec<LineKindTube>,
}

fn pneumatic() -> Discipline {
    Discipline::Pneumatic
}

/// `fluid.medium.edit` (`EditMedium`, doc 11 §4.3, FR-FLU-008): makes, changes or deletes a project medium.
///
/// - Without `medium`: a new medium with the values of `set` (required).
/// - With `medium` and `set`: the medium takes the values of `set`, its ID and provenance kept.
/// - With `medium` and no `set`: the medium is deleted with its definition points, with a notice naming how many.
/// - With `set` and `at`: each port of `at` then carries the medium, defined as `fluid.medium.define` defines it, in
///   the same step (the window's Medium row choosing a usual medium in a project without one).
///
/// Refused: an empty name; a discipline other than pneumatic, vacuum or hydraulic; a default tube against FI-05
/// (diameters larger than zero, the outer larger than the inner, a rating of zero or more); a tube part the project
/// does not hold (`NotFound`); a medium that does not exist (`NotFound`). Interactive, one undo step. Outcome: the
/// medium (none after a deletion).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditMedium {
    /// The medium; absent makes a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub medium: Option<Id<Medium>>,
    /// Its values; absent deletes `medium`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<MediumParam>,
    /// The fluid ports that take the medium in the same step (with `set`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Vec<crate::commands::device::HintCp>,
}

impl Command for EditMedium {
    const NAME: &'static str = "fluid.medium.edit";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if let Some(m) = self.medium {
            tx.require::<Medium>(m)?;
        }
        let Some(set) = &self.set else {
            let Some(m) = self.medium else {
                return tx.reject(text!("refusal-medium-nothing"));
            };
            let defs = tx
                .iter::<MediumDef>()
                .into_iter()
                .filter(|d| d.medium == m)
                .count();
            let name = tx
                .get::<Medium>(m)
                .map(|x| x.name.neutral_or_first().unwrap_or_default().to_owned())
                .unwrap_or_default();
            tx.delete((Kind::Medium, m.cast()))?;
            tx.notice(match defs {
                0 => text!("notice-medium-deleted", name),
                n => text!("notice-medium-deleted-points", name, n.to_string()),
            });
            return Ok(Outcome::default());
        };
        check_medium(tx, &set.name, &set.discipline)?;
        check_tube(tx, &set.default_tube)?;
        for t in &set.line_kind_tubes {
            check_tube(tx, &t.tube)?;
        }
        let value = |id: Id<Medium>, source_ref, extra| Medium {
            id,
            v: 1,
            name: set.name.clone(),
            code: set.code.clone(),
            discipline: set.discipline.clone(),
            p_nom: set.p_nom,
            quality: set.quality.clone(),
            t_range: set.t_range.clone(),
            colour: set.colour.clone(),
            default_tube: set.default_tube.clone(),
            line_kind_tubes: set.line_kind_tubes.clone(),
            source_ref,
            extra,
        };
        let id = match self.medium {
            Some(m) => {
                let old = tx.require::<Medium>(m)?;
                let new = value(m, old.source_ref.clone(), old.extra.clone());
                tx.update::<Medium>(m, |x| *x = new)?;
                m
            }
            None => {
                let id: Id<Medium> = tx.mint();
                tx.insert(value(id, None, Extra::new()))?;
                id
            }
        };
        if let Some((first, also)) = self.at.split_first() {
            DefineMedium {
                function: first.function,
                idx: first.idx,
                medium: Some(id),
                also: also.to_vec(),
            }
            .run(tx)?;
        }
        Ok(Outcome::primary((Kind::Medium, id.cast())))
    }
}

/// `fluid.medium.define` (`DefineMedium`, doc 11 §4.3, FR-FLU-009): the medium a fluid port carries, the seed of its
/// propagation; without `medium` the port's definition is removed.
///
/// FI-04: the port must be a fluid port, and its net holds at most one definition: a new one replaces the net's (at
/// this port or at another of the same net), so that a medium set at any port of a net is the net's. Each port of
/// `also` takes the same medium (or loses its definition) in the same step, checked alike (the window's medium set on
/// several tubes at once). Refused: a CP that is no fluid port (in words); a function or medium that does not exist
/// (`NotFound`). Interactive, one undo step. Outcome: the definition at the first port (the function after a removal).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DefineMedium {
    /// The function.
    #[schemars(with = "UuidS")]
    pub function: Id<Function>,
    /// The CP index.
    pub idx: u16,
    /// The medium; absent removes the port's definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub medium: Option<Id<Medium>>,
    /// Further ports that take the same medium (or lose their definition) in the same step, each as `function` and
    /// `idx`: the window's medium set on several tubes at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<crate::commands::device::HintCp>,
}

impl Command for DefineMedium {
    const NAME: &'static str = "fluid.medium.define";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if let Some(m) = self.medium {
            tx.require::<Medium>(m)?;
        }
        let first = self.define(tx, self.function, self.idx)?;
        for p in &self.also {
            self.define(tx, p.function, p.idx)?;
        }
        Ok(first)
    }
}

impl DefineMedium {
    /// The definition at one port: the port checked, the definitions of its net replaced (FI-04).
    fn define(&self, tx: &mut TxBuilder<'_>, f: Id<Function>, idx: u16) -> Result<Outcome, CmdError> {
        tx.require::<Function>(f)?;
        if !matches!(cp_fluid_class(tx, f, idx), FluidPortClass::Fluid(_)) {
            return tx.reject(text!(
                "refusal-connection-not-fluid-port",
                crate::words::cp(tx, f, idx)
            ));
        }
        let at = Endpoint::Cp(f, idx);
        // A new medium replaces the definition of the port's whole net, so that a net is never defined twice.
        let q = ew_derive::Q::new(tx.base_model());
        let net_of = |e: &Endpoint| ew_model::EndpointKey::of(e).and_then(|k| ew_derive::node_net(&q, k));
        let net = self.medium.and(net_of(&at));
        let held: Vec<(Kind, ew_ids::Id<()>)> = tx
            .iter::<MediumDef>()
            .into_iter()
            .filter(|d| d.at == at || (net.is_some() && net_of(&d.at) == net))
            .map(|d| (Kind::MediumDef, d.id.cast()))
            .collect();
        tx.delete_many(&held)?;
        let Some(medium) = self.medium else {
            return Ok(Outcome::primary((Kind::Function, f.cast())));
        };
        let id: Id<MediumDef> = tx.mint();
        tx.insert(MediumDef {
            id,
            v: 1,
            at,
            medium,
            source_ref: None,
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary((Kind::MediumDef, id.cast())))
    }
}

/// A value of a tube specification or a fitting, for [`SetTube`]'s `reset`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TubeField {
    /// The outer diameter.
    Od,
    /// The inner diameter.
    Id,
    /// The material.
    Material,
    /// The colour.
    Colour,
    /// The tube part.
    Part,
    /// The pressure rating.
    PRating,
    /// The temperature range.
    TRange,
    /// The fitting at end a.
    FittingA,
    /// The fitting at end b.
    FittingB,
}

/// The fluid lines of a selection, each checked; refused in words for a connection that is no fluid line.
pub(super) fn fluid_lines(
    tx: &TxBuilder<'_>,
    lines: &[Id<Connection>],
) -> Result<Vec<Id<Connection>>, CmdError> {
    let mut out = Vec::new();
    for l in lines {
        let c = tx.require::<Connection>(*l)?;
        if !matches!(c.kind, ConnectionKind::Fluid(_)) {
            return tx.reject(text!("refusal-fluid-line-not", line_words(tx, &c)));
        }
        if !out.contains(l) {
            out.push(*l);
        }
    }
    if out.is_empty() {
        return tx.reject(text!("refusal-fluid-lines-none"));
    }
    Ok(out)
}

/// `fluid.tube.set` (`SetTube`, doc 11 §4.3, FR-FLU-010): sets tube overrides and end fittings on a selection of
/// fluid lines.
///
/// Each value `set` gives replaces the line's override of it; each value `reset` names goes back to the derived
/// value (doc 11 §5.4); `fitting_a` and `fitting_b` set the fitting parts at the line's ends. The resulting overrides
/// of every line are checked against FI-05. Refused: no line; a connection that is no fluid line (in words); a tube
/// against FI-05 (in words); a part the project does not hold (`NotFound`). Interactive, one undo step. Outcome: the
/// first line.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTube {
    /// The lines.
    #[schemars(with = "Vec<UuidS>")]
    pub lines: Vec<Id<Connection>>,
    /// The values to set.
    #[serde(default, skip_serializing_if = "TubeSpec::is_empty")]
    pub set: TubeSpec,
    /// The fitting part at end a.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub fitting_a: Option<Id<Part>>,
    /// The fitting part at end b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub fitting_b: Option<Id<Part>>,
    /// The values that go back to the derived value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reset: Vec<TubeField>,
}

impl Command for SetTube {
    const NAME: &'static str = "fluid.tube.set";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let lines = fluid_lines(tx, &self.lines)?;
        for p in [self.fitting_a, self.fitting_b].into_iter().flatten() {
            tx.require::<LibCopy<Part>>(p)?;
        }
        for l in &lines {
            let c = tx.require::<Connection>(*l)?;
            let ConnectionKind::Fluid(mut line) = c.kind.clone() else {
                continue;
            };
            let s = &self.set;
            let t = &mut line.tube;
            if s.od.is_some() {
                t.od = s.od;
            }
            if s.id.is_some() {
                t.id = s.id;
            }
            if s.material.is_some() {
                t.material.clone_from(&s.material);
            }
            if s.colour.is_some() {
                t.colour.clone_from(&s.colour);
            }
            if s.part.is_some() {
                t.part.clone_from(&s.part);
            }
            if s.p_rating.is_some() {
                t.p_rating = s.p_rating;
            }
            if s.t_range.is_some() {
                t.t_range.clone_from(&s.t_range);
            }
            if let Some(p) = self.fitting_a {
                line.fitting_a = Some(PartRef::new(p));
            }
            if let Some(p) = self.fitting_b {
                line.fitting_b = Some(PartRef::new(p));
            }
            for f in &self.reset {
                match f {
                    TubeField::Od => line.tube.od = None,
                    TubeField::Id => line.tube.id = None,
                    TubeField::Material => line.tube.material = None,
                    TubeField::Colour => line.tube.colour = None,
                    TubeField::Part => line.tube.part = None,
                    TubeField::PRating => line.tube.p_rating = None,
                    TubeField::TRange => line.tube.t_range = None,
                    TubeField::FittingA => line.fitting_a = None,
                    TubeField::FittingB => line.fitting_b = None,
                }
            }
            check_tube(tx, &line.tube)?;
            tx.update::<Connection>(*l, |c| c.kind = ConnectionKind::Fluid(line))?;
        }
        Ok(Outcome::primary((Kind::Connection, lines[0].cast())))
    }
}

/// `fluid.length.set` (`SetLength`, doc 11 §4.3, FR-FLU-011): the manual length of a selection of fluid lines, or
/// none (`length` absent: the length is missing again). Refused: no line; a connection that is no fluid line; a
/// length of zero or less (in words). Interactive, one undo step. Outcome: the first line.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetLength {
    /// The lines.
    #[schemars(with = "Vec<UuidS>")]
    pub lines: Vec<Id<Connection>>,
    /// The length in nanometres; absent: missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub length: Option<Nm>,
}

impl Command for SetLength {
    const NAME: &'static str = "fluid.length.set";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let lines = fluid_lines(tx, &self.lines)?;
        let length = match self.length {
            Some(n) if n.0 <= 0 => {
                return tx.reject(text!("refusal-fluid-length-positive", ew_derive::mm_micro(n)));
            }
            Some(n) => LengthSource::Manual(n),
            None => LengthSource::Missing,
        };
        for l in &lines {
            tx.update::<Connection>(*l, |c| {
                if let ConnectionKind::Fluid(line) = &mut c.kind {
                    line.length = length.clone();
                }
            })?;
        }
        Ok(Outcome::primary((Kind::Connection, lines[0].cast())))
    }
}
