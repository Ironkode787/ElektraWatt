// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cylinder sensors (doc 11 §3.4): `sensor.add` (`AddSensors`), `sensor.connect` (`ConnectSensors`) and the rules of a
//! `senses` link that `device.link` and `fields.set` share. Normaliser N-FL-6 (`sensor_marks`) draws the marks.

use ew_derive::Q;
use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{
    Channel, ChannelState, Device, DeviceLink, DeviceLinkKind, Extra, FnDef, Function, Kind, LibCopy, Part,
    RepType, SensorPosition, StructureAssignment,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::device::{PartEntry, insert_template_functions};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use crate::words;

/// A sensor's position in words, in the reader's language ("retracted", "intermediate 2").
pub(crate) fn position_words(at: &SensorPosition) -> TextArg {
    ew_derive::text::sensor_position(at).into()
}

/// The rules of a device link's position (doc 11 §3.4 rules 1 and 12), shared by `device.link` and `fields.set`: a
/// `senses` link names its position, an intermediate position counts from 1, a position belongs to a `senses` link
/// only, an actuator holds one sensor per position and a sensor is mounted once. `link` may be in the transaction
/// already (a field set on it): the other links are read without it.
pub(crate) fn check_link_position(tx: &TxBuilder<'_>, link: &DeviceLink) -> Result<(), CmdError> {
    if link.kind != DeviceLinkKind::Senses {
        return match link.at {
            Some(_) => tx.reject(text!("refusal-device-link-position-kind")),
            None => Ok(()),
        };
    }
    let Some(at) = &link.at else {
        return tx.reject(text!("refusal-device-link-no-position"));
    };
    if *at == SensorPosition::Intermediate(0) {
        return tx.reject(text!("refusal-device-link-intermediate"));
    }
    let others: Vec<_> = tx
        .iter::<DeviceLink>()
        .into_iter()
        .filter(|l| l.id != link.id && l.kind == DeviceLinkKind::Senses)
        .collect();
    if let Some(held) = others
        .iter()
        .find(|l| l.to == link.to && l.at.as_ref() == Some(at))
    {
        return tx.reject(text!(
            "refusal-sensor-position-held",
            words::device(tx, link.to),
            words::device(tx, held.from),
            position_words(at)
        ));
    }
    if let Some(mounted) = others.iter().find(|l| l.from == link.from) {
        return tx.reject(text!(
            "refusal-sensor-mounted",
            words::device(tx, link.from),
            words::device(tx, mounted.to)
        ));
    }
    Ok(())
}

/// A sensor part (doc 11 §3.4 rule 2): one whose template's main entry is on a cylinder sensor mark, else refused
/// ("not mountable"); shared by `sensor.add`, `part.assign` on a mounted sensor and its table cell.
pub(crate) fn check_mountable(tx: &TxBuilder<'_>, part: Id<Part>) -> Result<(), CmdError> {
    let copy = tx.require::<LibCopy<Part>>(part)?;
    let mark = |r: &ew_schema::LibRef| {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        tx.get::<LibCopy<FnDef>>(def).is_some_and(|d| d.item.is_mark())
    };
    if !ew_derive::mountable(&copy.item, mark) {
        return tx.reject(text!("refusal-sensor-not-mountable", words::part(tx, part)));
    }
    Ok(())
}

/// Takes the structure slots off a sensor that is mounted: it stands where its actuator stands (doc 11 §3.4 rule 14).
pub(crate) fn drop_slots(sensor: &mut Device) {
    sensor.structure = StructureAssignment {
        extra: std::mem::take(&mut sensor.structure.extra),
        ..StructureAssignment::default()
    };
}

/// Whether `device` is mounted on an actuator (the `from` of a `senses` link).
pub(crate) fn is_mounted(tx: &TxBuilder<'_>, device: Id<Device>) -> bool {
    mounted_on(tx, device).is_some()
}

/// The actuator `device` is mounted on: the first of its `senses` links that closes no round, as
/// [`ew_derive::mount_of`] reads it.
pub(crate) fn mounted_on(tx: &TxBuilder<'_>, device: Id<Device>) -> Option<Id<Device>> {
    let links = (tx.iter::<DeviceLink>().into_iter()).filter(|l| {
        l.kind == DeviceLinkKind::Senses && tx.exists::<Device>(l.from) && tx.exists::<Device>(l.to)
    });
    let above = |d| tx.get::<Device>(d).map_or([None; 2], |d| ew_derive::held_by(&d));
    (ew_derive::round_free(links, above).0.into_iter())
        .find(|l| l.from == device)
        .map(|l| l.to)
}

/// The Actuator table's Sensor part cell (`fields.set` `sensor_part` on an actuator, doc 11 §3.4): the sensors mounted
/// on `actuator` take the held part `value` (`{"copy"}`) as Replace part… gives it (`part.assign` mode `replace`),
/// refused when the part is not mountable or the actuator holds no sensor.
pub(crate) fn set_sensor_part(
    tx: &mut TxBuilder<'_>,
    actuator: Id<Device>,
    value: &Value,
) -> Result<(), CmdError> {
    let part: ew_schema::PartRef = serde_json::from_value(value.clone()).map_err(|_| {
        CmdError::invalid_params(
            crate::commands::SetFields::NAME,
            "/value",
            text!("refusal-fields-tube-value"),
        )
    })?;
    let mut sensors: Vec<Id<Device>> = tx
        .iter::<DeviceLink>()
        .into_iter()
        .filter(|l| l.kind == DeviceLinkKind::Senses && l.to == actuator)
        .map(|l| l.from)
        .collect();
    sensors.sort();
    sensors.dedup();
    if sensors.is_empty() {
        return tx.reject(text!("refusal-sensor-part-none", words::device(tx, actuator)));
    }
    let assign = crate::commands::AssignPart {
        devices: sensors,
        part: part.copy,
        copies: Vec::new(),
        mode: crate::commands::AssignModeParam::Replace,
        from: None,
        added: None,
        qty: None,
        variant: part.variant,
        on_rail: crate::commands::OnRail::default(),
        take_off: Vec::new(),
    };
    assign.run(tx).map(|_| ())
}

/// The transaction's state as the derivation reads it.
fn planned(tx: &mut TxBuilder<'_>) -> Result<ew_model::Model, CmdError> {
    Ok(tx.planning_model()?.clone())
}

/// The rules of an actuator a sensor is mounted on (doc 11 §3.4 rule 12): an actuator, drawn on a fluid page (its
/// main representation a fluid one), where the mark is drawn.
pub(crate) fn check_actuator(tx: &TxBuilder<'_>, q: &Q, actuator: Id<Device>) -> Result<(), CmdError> {
    if !ew_derive::is_actuator(q, actuator) {
        return tx.reject(text!("refusal-sensor-not-actuator", words::device(tx, actuator)));
    }
    let fluid = (*q.get::<ew_derive::MainRep>(actuator))
        .and_then(|r| q.reps().get(r).map(|r| r.rep_type == RepType::Fluid))
        .unwrap_or(false);
    if !fluid {
        return tx.reject(text!(
            "refusal-sensor-actuator-undrawn",
            words::device(tx, actuator)
        ));
    }
    Ok(())
}

/// The mount of `device.link {kind: senses}` (doc 11 §3.4 rule 11): `from` a sensor whose main function is a mark,
/// `to` an actuator drawn on a fluid page that does not take its structure from the sensor (ADR-0009 amendment 11).
pub(crate) fn check_mount(
    tx: &mut TxBuilder<'_>,
    sensor: Id<Device>,
    actuator: Id<Device>,
) -> Result<(), CmdError> {
    let model = planned(tx)?;
    let q = Q::new(&model);
    if ew_derive::mark_function(&q, sensor).is_none() {
        return tx.reject(text!(
            "refusal-sensor-not-mounted-kind",
            words::device(tx, sensor)
        ));
    }
    check_actuator(tx, &q, actuator)?;
    // The edges EW-INV-015 keeps free of rounds: the mount, the strip and the parent.
    let mut seen = std::collections::BTreeSet::new();
    let mut open = vec![actuator];
    while let Some(d) = open.pop().filter(|_| !seen.contains(&sensor)) {
        if seen.insert(d) {
            let dev = tx.require::<Device>(d)?;
            open.extend(mounted_on(tx, d));
            open.extend(ew_derive::held_by(&dev).into_iter().flatten());
        }
    }
    if seen.contains(&sensor) {
        return tx.reject(text!(
            "refusal-sensor-mount-round",
            words::device(tx, sensor),
            words::device(tx, actuator)
        ));
    }
    Ok(())
}

/// `sensor.add` (`AddSensors`, doc 11 §3.4 rule 11): for each actuator in the order given and each position of `at`
/// it does not hold (retracted, the intermediates by number, extended), a sensor made from `part` as `device.place`
/// makes one from a part (its letter where the part is listed, B for the cylinder sensor; no counter: online numbering
/// gives them in that order), with no structure of its own (it stands where its actuator stands, rule 14) and the
/// `senses` link; normaliser N-FL-6 draws the marks.
///
/// - `copies`: library documents embedded first, as `device.place` embeds them (the part, its FnDefs and the mark's
///   symbol).
/// - A held position is skipped with the notice "-201M1 has -201B1 at retracted already"; the toast names what was
///   added and how to connect it.
/// - Refused, whole and in words: a part whose template's main entry is no cylinder sensor mark ("not mountable"), a
///   device that is no actuator, an actuator drawn on no fluid page, no position, intermediate 0, and every position
///   held already ("nothing to add").
///
/// Outcome: the first sensor added.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddSensors {
    /// The actuators, in the order their sensors are made.
    #[schemars(with = "Vec<UuidS>")]
    pub actuators: Vec<Id<Device>>,
    /// The positions to hold.
    pub at: Vec<SensorPosition>,
    /// The sensor part copy.
    #[schemars(with = "UuidS")]
    pub part: Id<Part>,
    /// The library documents to embed first (`lib/` JSON form); empty when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

impl Command for AddSensors {
    const NAME: &'static str = "sensor.add";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        crate::commands::assign::embed_closure(Self::NAME, tx, &self.copies)?;
        if self.actuators.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/actuators",
                text!("refusal-params-no-target"),
            ));
        }
        if self.at.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/at",
                text!("refusal-sensor-no-position"),
            ));
        }
        if self.at.contains(&SensorPosition::Intermediate(0)) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/at",
                text!("refusal-device-link-intermediate"),
            ));
        }
        check_mountable(tx, self.part)?;
        let copy = tx.require::<LibCopy<Part>>(self.part)?;
        let letter = crate::commands::plc::part_letter(tx, &copy.item)?;
        let mut at = self.at.clone();
        at.sort_by_key(|p| ew_derive::position_rank(Some(p)));
        at.dedup();
        let mut actuators: Vec<Id<Device>> = Vec::new();
        for a in &self.actuators {
            tx.require::<Device>(*a)?;
            if !actuators.contains(a) {
                actuators.push(*a);
            }
        }
        {
            let model = planned(tx)?;
            let q = Q::new(&model);
            for a in &actuators {
                check_actuator(tx, &q, *a)?;
            }
        }
        let mut added: Vec<(Id<Device>, SensorPosition)> = Vec::new();
        for a in &actuators {
            let held: Vec<(SensorPosition, Id<Device>)> = tx
                .iter::<DeviceLink>()
                .into_iter()
                .filter(|l| l.kind == DeviceLinkKind::Senses && l.to == *a)
                .filter_map(|l| Some((l.at.clone()?, l.from)))
                .collect();
            for p in &at {
                if let Some((_, sensor)) = held.iter().find(|(h, _)| h == p) {
                    let (actuator, sensor, p) = (*a, *sensor, p.clone());
                    tx.notice_named(move |tx| {
                        Some(text!(
                            "notice-sensor-held",
                            words::device(tx, actuator),
                            words::device(tx, sensor),
                            position_words(&p)
                        ))
                    });
                    continue;
                }
                let f = insert_template_functions(tx, self.part, 0, &letter, PartEntry::Any, None)?;
                let device = tx
                    .get::<Function>(f)
                    .and_then(|f| f.device)
                    .ok_or_else(|| CmdError::internal("the sensor's function has no device"))?;

                let link = DeviceLink {
                    id: tx.mint(),
                    v: 1,
                    from: device,
                    to: *a,
                    kind: DeviceLinkKind::Senses,
                    at: Some(p.clone()),
                    source_ref: None,
                    extra: Extra::new(),
                };
                tx.insert(link)?;
                added.push((device, p.clone()));
            }
        }
        let Some((first, _)) = added.first().cloned() else {
            let all = words::and_list(actuators.iter().map(|a| words::device(tx, *a)).collect());
            return tx.reject(text!("refusal-sensor-nothing-to-add", all));
        };
        tx.notice_named(move |tx| {
            let items = added
                .iter()
                .map(|(d, p)| {
                    text!(
                        "notice-sensor-added-item",
                        words::device(tx, *d),
                        position_words(p)
                    )
                    .into()
                })
                .collect();
            Some(text!("notice-sensors-added", words::and_list(items)))
        });
        Ok(Outcome::primary((Kind::Device, first.cast())))
    }
}

/// One sensor of [`ConnectSensors`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SensorPlug {
    /// The sensor.
    #[schemars(with = "UuidS")]
    pub sensor: Id<Device>,
    /// The input channel it plugs into; absent: unplug it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub input: Option<Id<Channel>>,
}

/// `sensor.connect` (`ConnectSensors`, doc 11 §3.4 rules 7 and 9, doc 10 §3.3): plugs each sensor into its input (the
/// channel's manual `target` becomes the sensor's main function, a stored state Spare is cleared), replacing an earlier
/// plug of the sensor, or unplugs it without `input`. With `undraw` the sensors' electrical representations are
/// deleted first, with the wires that end at their connection points (Plug in instead…).
///
/// Refused, whole and in words: a device that is no cylinder sensor; an input that is not free (no digital input,
/// reserved or deactivated, a target of another device, a wire on its pin), naming its sensor where one holds it; one
/// input given to two sensors; a sensor drawn on an electrical page without `undraw`; unplugging a sensor that is not
/// plugged. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectSensors {
    /// The sensors with their inputs.
    pub sensors: Vec<SensorPlug>,
    /// Delete the sensors' electrical representations first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undraw: bool,
}

impl Command for ConnectSensors {
    const NAME: &'static str = "sensor.connect";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.sensors.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/sensors",
                text!("refusal-params-no-target"),
            ));
        }
        let model = planned(tx)?;
        let q = Q::new(&model);
        let free = ew_derive::free_inputs(&q, None);
        // What each sensor is: its mark, its electrical representations, its plugged channels.
        struct Plan {
            sensor: Id<Device>,
            mark: Id<Function>,
            input: Option<Id<Channel>>,
            drawn: Vec<Id<ew_schema::Representation>>,
            plugged: Vec<Id<Channel>>,
        }
        let mut plans: Vec<Plan> = Vec::new();
        let mut given: Vec<(Id<Channel>, Id<Device>)> = Vec::new();
        for s in &self.sensors {
            tx.require::<Device>(s.sensor)?;
            let Some(mark) = ew_derive::mark_function(&q, s.sensor) else {
                return tx.reject(text!("refusal-sensor-not-sensor", words::device(tx, s.sensor)));
            };
            let functions = tx.functions_of_device(s.sensor);
            let drawn: Vec<_> = functions
                .iter()
                .filter(|f| **f != mark)
                .flat_map(|f| tx.reps_of_function(*f))
                .collect();
            let plugged: Vec<Id<Channel>> = tx
                .iter::<Channel>()
                .into_iter()
                .filter(|c| c.target.is_some_and(|t| functions.contains(&t)))
                .map(|c| c.id)
                .collect();
            match s.input {
                None if plugged.is_empty() => {
                    return tx.reject(text!("refusal-sensor-not-plugged", words::device(tx, s.sensor)));
                }
                None => {}
                Some(input) => {
                    let channel = tx.require::<Channel>(input)?;
                    let name = |tx: &TxBuilder<'_>| {
                        let address = ew_derive::channel_address_text(&q, input)
                            .unwrap_or_else(|| channel.number.to_string());
                        let station = ew_derive::station_of(&q, channel.module).unwrap_or(channel.module);
                        (address, words::device(tx, station))
                    };
                    if let Some((_, other)) = given.iter().find(|(c, _)| *c == input) {
                        let (address, station) = name(tx);
                        return tx.reject(text!(
                            "refusal-sensor-input-twice",
                            address,
                            station,
                            words::device(tx, *other),
                            words::device(tx, s.sensor)
                        ));
                    }
                    given.push((input, s.sensor));
                    let own = plugged.contains(&input);
                    if !own && !free.iter().any(|f| f.channel == input) {
                        let (address, station) = name(tx);
                        let target = q
                            .get::<ew_derive::ChannelTargets>(channel.module)
                            .iter()
                            .find(|t| t.channel == input)
                            .and_then(|t| t.device);
                        return tx.reject(match target {
                            // A manual target is a plug; any other one is reached by the wiring.
                            Some(d) if channel.target.is_some() => {
                                text!(
                                    "refusal-sensor-input-plugged",
                                    address,
                                    station,
                                    words::device(tx, d)
                                )
                            }
                            Some(d) => text!(
                                "refusal-sensor-input-wired",
                                address,
                                station,
                                words::device(tx, d)
                            ),
                            None => text!("refusal-sensor-input-taken", address, station),
                        });
                    }
                    if let Some(rep) = drawn.first().filter(|_| !self.undraw) {
                        let page = tx.require::<ew_schema::Representation>(*rep)?.page;
                        let folio = words::folio(tx, page).unwrap_or_default();
                        return tx.reject(text!("refusal-sensor-drawn", words::device(tx, s.sensor), folio));
                    }
                }
            }
            plans.push(Plan {
                sensor: s.sensor,
                mark,
                input: s.input,
                drawn,
                plugged,
            });
        }
        drop(q);
        if self.undraw {
            let mut keys: Vec<ew_model::AnyKey> = Vec::new();
            for p in &plans {
                for f in tx
                    .functions_of_device(p.sensor)
                    .into_iter()
                    .filter(|f| *f != p.mark)
                {
                    keys.extend(
                        tx.connections_of_function(f)
                            .into_iter()
                            .map(|c| (Kind::Connection, c.cast())),
                    );
                }
                keys.extend(p.drawn.iter().map(|r| (Kind::Representation, r.cast())));
            }
            keys.sort();
            keys.dedup();
            if !keys.is_empty() {
                tx.delete_many(&keys)?;
            }
        }
        for p in &plans {
            for c in &p.plugged {
                tx.update::<Channel>(*c, |c| c.target = None)?;
            }
            match p.input {
                Some(input) => {
                    let mark = p.mark;
                    tx.update::<Channel>(input, |c| {
                        c.target = Some(mark);
                        if c.state == Some(ChannelState::Spare) {
                            c.state = None;
                        }
                    })?;
                }
                None => {
                    let (sensor, channel) = (p.sensor, p.plugged[0]);
                    let module = tx.require::<Channel>(channel)?.module;
                    let base = Q::new(tx.base_model());
                    let address = ew_derive::channel_address_text(&base, channel).unwrap_or_default();
                    let station = ew_derive::station_of(&base, module).unwrap_or(module);
                    tx.notice_named(move |tx| {
                        Some(text!(
                            "notice-sensor-unplugged",
                            words::device(tx, sensor),
                            address.clone(),
                            words::device(tx, station)
                        ))
                    });
                }
            }
        }
        Ok(Outcome::default())
    }
}
