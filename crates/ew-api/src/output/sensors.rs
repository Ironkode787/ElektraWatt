// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cylinder sensors in the window (doc 11 §3.4): a sensor as its menus and rows offer it, an actuator's sensors, the free
//! inputs a sensor plugs into, the parts a sensor is made of, and the commands the window sends (`sensor.add` with the
//! copies it needs, `sensor.connect` into a station's free inputs).
//!
//! Not here: the derivation (`ew_derive::sensors`); the Properties rows (`properties/fluid_rows.rs`); the Actuator table
//! (`navigators/fluid.rs`).

use std::collections::BTreeSet;

use ew_derive::{Q, SensorWay};
use ew_ids::{Id, Uuid};
use ew_schema::{Device, FnDef, LibDocument, Part, RepType, SensorPosition};
use serde_json::Value;

use crate::commands::{AddSensors, ConnectSensors, SensorPlug};
use crate::library_ops::symbol_to_bring;
use crate::{AnyCommand, Session};

/// What [`Session::plug_terminal`] gives: the command, the pairs it makes ("-201B1", "I4.0") and the tags of the
/// wired sensors it leaves out.
pub type TerminalPlug = (AnyCommand, Vec<(String, String)>, Vec<String>);

/// How a sensor reaches its input (doc 11 §3.4 rules 6 to 8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SensorConnection {
    /// Plugged into a channel: its address ("I4.1"), its station's tag and where the input is drawn ("104-F12"), if
    /// anywhere.
    Plugged {
        /// The channel.
        channel: Uuid,
        /// Its address.
        address: String,
        /// Its station's tag.
        station: String,
        /// Where the input is drawn.
        place: Option<String>,
    },
    /// Wired to a channel through its electrical symbol: the address.
    Wired {
        /// The channel.
        channel: Uuid,
        /// Its address.
        address: String,
    },
    /// Neither (EW-FL-017).
    None,
}

/// A mounted cylinder sensor as the window offers it (doc 11 §3.4).
#[derive(Clone, PartialEq, Debug)]
pub struct SensorFacts {
    /// The sensor.
    pub sensor: Uuid,
    /// Its tag ("-201B1").
    pub tag: String,
    /// The actuator it is mounted on.
    pub actuator: Uuid,
    /// The actuator's tag.
    pub actuator_tag: String,
    /// The position as the commands name it (`"retracted"`, `{"intermediate": 2}`); `null` for a link without one.
    pub at: Value,
    /// The position in words ("retracted").
    pub position: crate::Text,
    /// Its input.
    pub connection: SensorConnection,
    /// The input in words ("I0.3 (105-C4)", "I4.1 (plugged into -201K1)", "not connected").
    pub input: crate::Text,
    /// Its electrical function; `None` for a sensor that is plugged only (its part draws no electrical symbol).
    pub electrical: Option<Uuid>,
    /// Where the electrical function is drawn ("105-C4"); `None` while it is not.
    pub drawn: Option<String>,
    /// The station whose valve drives the actuator, with its tag: a valve terminal whose cylinders' sensors plug in
    /// together.
    pub terminal: Option<(Uuid, String)>,
}

/// One free input a sensor may be plugged into.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SensorInputChoice {
    /// The channel.
    pub channel: Uuid,
    /// Its station.
    pub station: Uuid,
    /// The station's tag.
    pub station_tag: String,
    /// The address ("I4.1"); empty when it does not resolve.
    pub address: String,
}

/// Whether a wire ends at the sensor's electrical symbol: such a sensor waits for no input, also while its wires reach
/// none (doc 11 §3.4 rule 7).
fn wired(q: &Q, sensor: Id<Device>) -> bool {
    let mark = ew_derive::mark_function(q, sensor);
    (q.idx().functions_of_device(sensor))
        .filter(|f| Some(*f) != mark)
        .any(|f| !q.idx().connected_cps_of_function(f).is_empty())
}

/// The facts of a mounted sensor; `None` for a device mounted nowhere.
fn facts(q: &Q, sensor: Id<Device>) -> Option<SensorFacts> {
    let mount = ew_derive::mount_of(q, sensor)?;
    let input = ew_derive::sensor_input(q, sensor);
    let address = |c| ew_derive::channel_address_text(q, c).unwrap_or_default();
    let connection = match &input {
        Some(i) if i.way == SensorWay::Plugged => SensorConnection::Plugged {
            channel: i.channel.as_uuid(),
            address: address(i.channel),
            station: ew_derive::short_tag(q, ew_derive::station_of(q, i.module).unwrap_or(i.module)),
            place: ew_derive::input_rep(q, i.channel).and_then(|r| ew_derive::rep_place_text(q, r)),
        },
        Some(i) => SensorConnection::Wired {
            channel: i.channel.as_uuid(),
            address: address(i.channel),
        },
        None => SensorConnection::None,
    };
    let electrical = ew_derive::electrical_function(q, sensor);
    let drawn = ew_derive::electrical_place(q, sensor);
    let words = ew_derive::input_words(q, sensor, input.as_ref());
    Some(SensorFacts {
        sensor: sensor.as_uuid(),
        tag: ew_derive::short_tag(q, sensor),
        actuator: mount.actuator.as_uuid(),
        actuator_tag: ew_derive::short_tag(q, mount.actuator),
        at: mount
            .at
            .as_ref()
            .and_then(|a| serde_json::to_value(a).ok())
            .unwrap_or(Value::Null),
        position: mount.at.as_ref().map_or_else(
            || text!("sensor-position-unknown"),
            ew_derive::text::sensor_position,
        ),
        connection,
        input: crate::Text::bare(crate::TextArg::Ml(words)),
        electrical: electrical.map(|f| f.as_uuid()),
        drawn,
        terminal: ew_derive::driving_station(q, mount.actuator)
            .map(|s| (s.as_uuid(), ew_derive::short_tag(q, s))),
    })
}

impl Session {
    /// The mounted cylinder sensor `device` (doc 11 §3.4): its mount, its input and its drawing; `None` for a device
    /// mounted nowhere.
    pub fn sensor_facts(&self, device: Uuid) -> Option<SensorFacts> {
        facts(&self.query(), Id::from_uuid(device))
    }

    /// Whether `device` is an actuator a sensor is mounted on (doc 11 §3.4): a cylinder, a gripper or a drive, or a
    /// device a sensor is mounted on already.
    pub fn is_actuator(&self, device: Uuid) -> bool {
        ew_derive::is_actuator(&self.query(), Id::from_uuid(device))
    }

    /// The sensors mounted on `device`, in position order; `None` for a device that is no actuator.
    pub fn actuator_sensors(&self, device: Uuid) -> Option<Vec<SensorFacts>> {
        let q = self.query();
        let d = Id::from_uuid(device);
        ew_derive::is_actuator(&q, d).then(|| {
            ew_derive::sensors_of(&q, d)
                .iter()
                .filter_map(|m| facts(&q, m.sensor))
                .collect()
        })
    }

    /// The free inputs (doc 10 §3.3) in the order offered: those of the station that drives the actuator of `sensor`
    /// first, then the other stations' by tag.
    pub fn sensor_inputs(&self, sensor: Uuid) -> Vec<SensorInputChoice> {
        let q = self.query();
        let first = ew_derive::mount_of(&q, Id::from_uuid(sensor))
            .and_then(|m| ew_derive::driving_station(&q, m.actuator));
        ew_derive::free_inputs(&q, first)
            .into_iter()
            .map(|f| SensorInputChoice {
                channel: f.channel.as_uuid(),
                station: f.station.as_uuid(),
                station_tag: ew_derive::short_tag(&q, f.station),
                address: f.address,
            })
            .collect()
    }

    /// The `sensor.connect` that plugs the sensors of `sensors` that are not connected, in the order given, into the
    /// free inputs of `station` in their order (the Actuator table's Plug into inputs of -201K1): the command and the
    /// pairs it makes ("-201B1", "I4.0"). Refused in words when none of them waits for an input, or the station has
    /// fewer free inputs than they are ("-201K1 has 6 free inputs for 8 sensors: choose fewer sensors or another
    /// station"). A sensor drawn on a page is refused by the command, as a drawn one (Plug in instead…).
    ///
    /// # Errors
    ///
    /// The refusal in words.
    pub fn plug_into_station(
        &self,
        sensors: &[Uuid],
        station: Uuid,
    ) -> Result<(AnyCommand, Vec<(String, String)>), crate::Text> {
        self.connect_into(sensors, station, false)
    }

    /// [`Session::plug_into_station`]; with `undraw` the drawings of the waiting sensors go in the same step.
    fn connect_into(
        &self,
        sensors: &[Uuid],
        station: Uuid,
        undraw: bool,
    ) -> Result<(AnyCommand, Vec<(String, String)>), crate::Text> {
        let q = self.query();
        let waiting: Vec<Id<Device>> = sensors
            .iter()
            .map(|s| Id::from_uuid(*s))
            .filter(|s| ew_derive::mount_of(&q, *s).is_some() && ew_derive::sensor_input(&q, *s).is_none())
            .collect();
        if waiting.is_empty() {
            return Err(text!("sensor-none-waiting"));
        }
        let station = Id::<Device>::from_uuid(station);
        let free: Vec<ew_derive::FreeInput> = ew_derive::free_inputs(&q, Some(station))
            .into_iter()
            .filter(|f| f.station == station)
            .collect();
        if free.len() < waiting.len() {
            return Err(text!(
                "sensor-inputs-short",
                ew_derive::short_tag(&q, station),
                free.len().to_string(),
                waiting.len().to_string()
            ));
        }
        let pairs: Vec<(String, String)> = waiting
            .iter()
            .zip(&free)
            .map(|(s, f)| (ew_derive::short_tag(&q, *s), f.address.clone()))
            .collect();
        let cmd = ConnectSensors {
            sensors: waiting
                .iter()
                .zip(&free)
                .map(|(s, f)| SensorPlug {
                    sensor: *s,
                    input: Some(f.channel),
                })
                .collect(),
            undraw: undraw
                && waiting
                    .iter()
                    .any(|s| ew_derive::electrical_place(&q, *s).is_some()),
        };
        let cmd = AnyCommand::of(&cmd).map_err(|_| text!("sensor-none-waiting"))?;
        Ok((cmd, pairs))
    }

    /// The `sensor.connect` that plugs every waiting sensor of the cylinders the valves of `station` drive into the
    /// station's free inputs, in the order of the valve positions and on each cylinder of the sensor positions: the
    /// command, the pairs it makes and the tags of the sensors left out. A sensor waits while it is neither plugged nor
    /// wired: one drawn and not wired loses its drawing in the same step, as the single plug does; one with a wire that
    /// reaches no input is left out. Refused in words when none waits, or the free inputs are fewer than the sensors
    /// that wait.
    ///
    /// # Errors
    ///
    /// The refusal in words.
    pub fn plug_terminal(&self, station: Uuid) -> Result<TerminalPlug, crate::Text> {
        let q = self.query();
        let id = Id::<Device>::from_uuid(station);
        let mut cylinders: Vec<Id<Device>> = Vec::new();
        for valve in q
            .get::<ew_derive::ValveTerminalRows>(())
            .iter()
            .filter_map(|r| r.device)
        {
            if ew_derive::station_of(&q, valve) == Some(id)
                && let Some(cylinder) = ew_derive::tracked_target(&q, valve)
                && !cylinders.contains(&cylinder)
            {
                cylinders.push(cylinder);
            }
        }
        let (left, waiting): (Vec<Id<Device>>, Vec<Id<Device>>) = (cylinders.iter())
            .flat_map(|c| {
                ew_derive::sensors_of(&q, *c)
                    .iter()
                    .map(|m| m.sensor)
                    .collect::<Vec<_>>()
            })
            .filter(|s| ew_derive::sensor_input(&q, *s).is_none())
            .partition(|s| wired(&q, *s));
        let left: Vec<String> = left.iter().map(|s| ew_derive::short_tag(&q, *s)).collect();
        let waiting: Vec<Uuid> = waiting.iter().map(|s| s.as_uuid()).collect();
        let free = (ew_derive::free_inputs(&q, Some(id)).iter())
            .filter(|f| f.station == id)
            .count();
        if free < waiting.len() {
            return Err(text!(
                "sensor-terminal-inputs-short",
                ew_derive::short_tag(&q, id),
                free.to_string(),
                waiting.len().to_string(),
                (waiting.len() - free).to_string()
            ));
        }
        drop(q);
        let (command, pairs) = self.connect_into(&waiting, station, true)?;
        Ok((command, pairs, left))
    }

    /// The parts a cylinder sensor is made of (doc 11 §3.4 rule 2): the project's mountable parts, then the libraries'
    /// it does not hold, each `(copy ID, "<number> (<maker>)", whether the starter library holds it)`; the person's own
    /// first, then by part number.
    pub fn sensor_parts(&self) -> Vec<(Uuid, String, bool)> {
        let q = self.query();
        let reg = self.libraries();
        let mark_def = |r: &ew_schema::LibRef| {
            let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
            q.fndefs().get(def).is_some_and(|d| d.item.is_mark())
                || matches!(reg.resolve(r), Ok(LibDocument::Fndef(c)) if c.item.is_mark())
                || crate::output::editing::starter_fndef(def).is_some_and(|c| c.item.is_mark())
        };
        let starter = ew_schema::starter::LIBRARY;
        let mut out: Vec<(bool, String, Uuid, String)> = Vec::new();
        let mut seen: BTreeSet<Uuid> = BTreeSet::new();
        let mut push = |library: Uuid, id: Uuid, part: &Part| {
            if mark_def_ok(part, &mark_def) && seen.insert(id) {
                let number = part.part_number.as_str().to_owned();
                let maker = self.library_manufacturer(&part.manufacturer);
                out.push((
                    library == starter,
                    number.clone(),
                    id,
                    format!("{number} ({maker})"),
                ));
            }
        };
        for (id, p) in q.parts().iter() {
            push(p.library_id.as_uuid(), id.as_uuid(), &p.item);
        }
        for c in self.library_parts() {
            push(c.library_id.as_uuid(), c.id.as_uuid(), &c.item);
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| ew_mltext::natural_cmp(&a.1, &b.1)));
        out.into_iter()
            .map(|(starter, _, id, words)| (id, words, starter))
            .collect()
    }

    /// The `sensor.add` the window sends (doc 11 §3.4 rule 11): `at` as the commands name the positions, with the
    /// copies the part and its marks need: the part's closure where a library holds it, its template's FnDefs and,
    /// for the grid of each actuator's fluid page, the symbol that draws the mark where the project holds none.
    ///
    /// # Errors
    ///
    /// A position that does not read, or a part's closure that does not resolve, in words.
    pub fn add_sensors_command(
        &self,
        actuators: &[Uuid],
        at: &[Value],
        part: Uuid,
    ) -> Result<AnyCommand, crate::Text> {
        let at: Vec<SensorPosition> = at
            .iter()
            .map(|v| serde_json::from_value(v.clone()))
            .collect::<Result<_, _>>()
            .map_err(|_| text!("sensor-position-unread"))?;
        let mut copies: Vec<Value> = match self.starter_embed_part(part, "") {
            Ok(e) => e.map(|e| e.copies).unwrap_or_default(),
            Err(missing) => return Err(text!("sensor-part-unresolved", missing.join(", "))),
        };
        let q = self.query();
        let item = q
            .parts()
            .get(Id::from_uuid(part))
            .map(|c| c.item.clone())
            .or_else(|| {
                let r = self.library_part_ref(part)?;
                match self.libraries().resolve(&r) {
                    Ok(LibDocument::Part(c)) => Some(c.item),
                    _ => None,
                }
            });
        let mark = item
            .as_ref()
            .and_then(|p| p.function_template.iter().find(|e| e.main));
        let mut grids: Vec<ew_units::Grid> = Vec::new();
        for a in actuators {
            let grid = (*q.get::<ew_derive::MainRep>(Id::from_uuid(*a)))
                .and_then(|r| q.reps().get(r))
                .and_then(|r| q.pages().get(r.page))
                .map(|p| p.grid);
            if let Some(g) = grid
                && !grids.contains(&g)
            {
                grids.push(g);
            }
        }
        if let Some(entry) = mark {
            let def: Id<FnDef> =
                ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
            let symbols = self.symbols_at_hand(&q);
            for g in grids {
                if let Some(symbol) = symbol_to_bring(&q, &symbols, (Some(entry), def), &RepType::Fluid, g)
                    && !copies.iter().any(|c| c["id"] == symbol.id.as_uuid().to_string())
                    && let Ok(v) = serde_json::to_value(LibDocument::Symbol(symbol.clone()))
                {
                    copies.push(v);
                }
            }
        }
        let cmd = AddSensors {
            actuators: actuators.iter().map(|a| Id::from_uuid(*a)).collect(),
            at,
            part: Id::from_uuid(part),
            copies,
        };
        AnyCommand::of(&cmd).map_err(|_| text!("sensor-position-unread"))
    }

    /// The sensors `cmd` (a `sensor.add`) would make, by tag and position in words in the order made: what the Add
    /// sensors form says it adds.
    ///
    /// # Errors
    ///
    /// The command's refusal.
    pub fn sensors_added(&mut self, cmd: &AnyCommand) -> Result<Vec<(String, crate::Text)>, crate::CmdError> {
        let before: BTreeSet<Id<Device>> = self
            .query()
            .get::<ew_derive::SensorMounts>(())
            .by_sensor
            .keys()
            .copied()
            .collect();
        let preview = self.preview(cmd)?;
        let q = Q::new(preview.candidate());
        let mounts = q.get::<ew_derive::SensorMounts>(());
        // Online numbering gives the tags in the order made.
        let mut added: Vec<(String, crate::Text)> = mounts
            .by_sensor
            .values()
            .filter(|m| !before.contains(&m.sensor))
            .map(|m| {
                let at = m.at.as_ref().map_or_else(
                    || text!("sensor-position-unknown"),
                    ew_derive::text::sensor_position,
                );
                (ew_derive::short_tag(&q, m.sensor), at)
            })
            .collect();
        added.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
        Ok(added)
    }
}

/// Whether a part's template's main entry is a mark, as `mark_def` tells.
fn mark_def_ok(part: &Part, mark_def: &impl Fn(&ew_schema::LibRef) -> bool) -> bool {
    ew_derive::mountable(part, mark_def)
}
