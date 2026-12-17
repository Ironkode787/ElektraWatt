// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's cylinder sensors (doc 11 §3.4): Add sensors… and its form, Draw sensor… one sensor after another with
//! the HUD's count, Plug into an input… and its list, Unplug, Delete sensor, and the entries a sensor's menus and rows
//! offer by its way ([`sensor_entries`], the one list of them).
//!
//! Not here: what a sensor is and where its input is (`ew_derive::sensors`); the session's facts and commands
//! (`ew_api::output::sensors`); the Actuator table's rows (`navigators/fluid.rs` of ew-api) and its menu
//! (`shell/context_menu.rs`).

use ew_api::commands::{ConnectSensors, DeleteSelection, KindName, SensorPlug, TargetRef};
use ew_api::output::{Id, SensorConnection, SensorFacts, Uuid};
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::bulk::bool_text_param;
use crate::shell::creation::{ADD_SENSORS, DRAW_SENSOR, PLUG_SENSOR};
use crate::shell::forms::{FormDialog, text_param};
use crate::shell::natural::natural_cmp;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Mode, Outcome, failed};
use crate::strings;
use crate::strings::Key;

/// One entry a sensor's menus and rows offer: the action, its parameters, its label and, for an entry shown greyed,
/// why in words.
pub(crate) struct SensorEntry {
    /// The action.
    pub(crate) action: &'static str,
    /// Its parameters.
    pub(crate) params: Value,
    /// Its label.
    pub(crate) label: Key<'static>,
    /// Why it is greyed; `None` for an entry that runs.
    pub(crate) greyed: Option<String>,
}

/// The input entries of the mounted sensor `facts` by its way (doc 11 §3.4, Properties): not connected, Draw on an
/// electrical page… (greyed with why for a part without an electrical symbol; Go to its symbol where it is drawn
/// unwired) and Plug into an input…; plugged, Go to input, Plug into another input…, Wire instead… and Unplug; wired,
/// Go to its symbol and Plug in instead…. The mark's menu, the electrical symbol's, the Properties rows' "⋯" and the
/// Actuator table offer these.
pub(crate) fn sensor_entries(facts: &SensorFacts) -> Vec<SensorEntry> {
    let ids = json!({ "sensors": [facts.sensor.to_string()] });
    let entry = |action, params: &Value, label| SensorEntry {
        action,
        params: params.clone(),
        label,
        greyed: None,
    };
    let go = |place: &String, label| entry("nav.goto", &json!({ "text": place }), label);
    // Draw… for a sensor whose part draws an electrical symbol; Go to its symbol where it is drawn already.
    let draw = |label| match (&facts.electrical, &facts.drawn) {
        (None, _) => Some(SensorEntry {
            greyed: Some(strings::format(
                key!("reason-sensor-no-electrical"),
                &[&facts.tag],
            )),
            ..entry("fluid.draw_sensor", &ids, label)
        }),
        (Some(_), None) => Some(entry("fluid.draw_sensor", &ids, label)),
        (Some(_), Some(_)) => None,
    };
    let mut out = Vec::new();
    match &facts.connection {
        SensorConnection::None => {
            match &facts.drawn {
                Some(place) => out.push(go(place, key!("sensor-entry-go-symbol"))),
                None => out.extend(draw(key!("sensor-entry-draw"))),
            }
            out.push(entry("fluid.plug_sensor", &ids, key!("sensor-entry-plug")));
        }
        SensorConnection::Plugged { place, .. } => {
            if let Some(place) = place {
                out.push(go(place, key!("sensor-entry-go-input")));
            }
            out.push(entry(
                "fluid.plug_sensor",
                &ids,
                key!("sensor-entry-plug-another"),
            ));
            out.extend(draw(key!("sensor-entry-wire-instead")));
            out.push(entry("fluid.unplug_sensor", &ids, key!("sensor-entry-unplug")));
        }
        SensorConnection::Wired { .. } => {
            if let Some(place) = &facts.drawn {
                out.push(go(place, key!("sensor-entry-go-symbol")));
            }
            out.push(entry(
                "fluid.plug_sensor",
                &ids,
                key!("sensor-entry-plug-instead"),
            ));
        }
    }
    out
}

/// A sensor with the position it is mounted at, as the Add sensors… form and its toast list them: "-201B1 (retracted)".
fn added_words(added: &[(String, ew_api::Text)]) -> String {
    let items: Vec<String> = added
        .iter()
        .map(|(tag, at)| strings::format(key!("sensor-added-item"), &[tag, &strings::render(at)]))
        .collect();
    strings::and_list(&items)
}

impl Area<State> {
    /// The actuators of the selection (a cylinder, a gripper or a drive, or a device a sensor is mounted on), by tag.
    pub(crate) fn selected_actuators(&self) -> Vec<Uuid> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let mut out: Vec<(String, Uuid)> = self
            .selected_devices()
            .into_iter()
            .filter(|d| session.is_actuator(*d))
            .map(|d| (session.device_tag(d).unwrap_or_default(), d))
            .collect();
        out.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        out.into_iter().map(|(_, d)| d).collect()
    }

    /// `fluid.add_sensors {actuators?, at?, retracted?, extended?, intermediate?, part?}` (Add sensors…, doc 11 §3.4
    /// rule 11): `sensor.add` on the actuators named (else the selected ones) at the positions `at` names (as the
    /// commands name them), else at those ticked (Retracted and Extended unless said otherwise; Intermediate the next
    /// intermediate number), of the part `part` (its copy ID), else of the part used last, else of the starter
    /// library's; the toast names the sensors it made and how to connect them. In the window without `part` the form
    /// asks, its line under the part saying what it adds.
    pub(crate) fn act_fluid_add_sensors(&mut self, p: &Map<String, Value>) -> Outcome {
        let action = ADD_SENSORS.action;
        let actuators = if p.contains_key("actuators") {
            or_return!(self.records_param(p, "actuators"))
        } else {
            self.selected_actuators()
        };
        if actuators.is_empty() {
            return Outcome::refused(key!("reason-sensor-select-actuator"));
        }
        let part = match text_param(p, "part") {
            Err(e) => return e,
            Ok(t) if t.is_empty() => None,
            Ok(t) => match t.parse::<Uuid>() {
                Ok(u) => Some(u),
                Err(_) => return failed(key!("error-bad-param"), &["part"]),
            },
        };
        let at = or_return!(self.sensor_positions(p, &actuators));
        let Some(part) = part.or_else(|| self.default_sensor_part()) else {
            return Outcome::refused(key!("reason-sensor-no-part"));
        };
        if self.mode == Mode::Gui && !p.contains_key("part") && !self.in_form_of(action) {
            return self.open_add_sensors(&actuators, &at, part);
        }
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let cmd = match session.add_sensors_command(&actuators, &at, part) {
            Ok(cmd) => cmd,
            Err(reason) => return self.form_done(action, Outcome::Refused { reason }),
        };
        let out = self.run_commit(&cmd);
        if out != Outcome::Done {
            return self.form_done(action, out);
        }
        self.state_mut().sensor_part = Some(part);
        // The command's notices: the sensors it made and how to connect them, the positions held already.
        let said = self.tools.commit_notices.join(" ");
        if !said.is_empty() {
            self.notify(said, true);
        }
        self.form_done(action, Outcome::Done)
    }

    /// The positions of Add sensors… as the commands name them: `at` (a list), else the ticks `retracted`, `extended`
    /// (both on unless said otherwise) and `intermediate` (off unless said; the next intermediate number of the
    /// actuators); refused without any.
    fn sensor_positions(&self, p: &Map<String, Value>, actuators: &[Uuid]) -> Result<Vec<Value>, Outcome> {
        if let Some(at) = p.get("at") {
            return match at {
                Value::Array(at) if !at.is_empty() => Ok(at.clone()),
                _ => Err(failed(key!("error-bad-param"), &["at"])),
            };
        }
        let mut at = Vec::new();
        if bool_text_param(p, "retracted", true)? {
            at.push(json!("retracted"));
        }
        if bool_text_param(p, "intermediate", false)? {
            let held = self
                .project_session()
                .map(|s| {
                    actuators
                        .iter()
                        .flat_map(|a| s.actuator_sensors(*a).unwrap_or_default())
                        .filter_map(|f| f.at.get("intermediate").and_then(Value::as_u64))
                        .max()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            at.push(json!({ "intermediate": held + 1 }));
        }
        if bool_text_param(p, "extended", true)? {
            at.push(json!("extended"));
        }
        if at.is_empty() {
            return Err(Outcome::refused(key!("reason-sensor-no-position")));
        }
        Ok(at)
    }

    /// The part Add sensors… offers first: the one used last while it is still offered, else the starter library's,
    /// else the first offered.
    fn default_sensor_part(&self) -> Option<Uuid> {
        let parts = self.project_session()?.sensor_parts();
        let last = self.state().sensor_part;
        parts
            .iter()
            .find(|(id, _, _)| Some(*id) == last)
            .or_else(|| parts.iter().find(|(_, _, starter)| *starter))
            .or_else(|| parts.first())
            .map(|(id, _, _)| *id)
    }

    /// Opens the Add sensors… form for `actuators` with the positions `at` ticked and `part` chosen.
    fn open_add_sensors(&mut self, actuators: &[Uuid], at: &[Value], part: Uuid) -> Outcome {
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let tags: Vec<String> = actuators
            .iter()
            .map(|a| session.device_tag(*a).unwrap_or_default())
            .collect();
        let words = match tags.as_slice() {
            [first, .., last] if tags.len() > 3 => strings::format(
                key!("sensor-form-actuators-many"),
                &[&tags.len().to_string(), first, last],
            ),
            _ => strings::and_list(&tags),
        };
        let ids = actuators
            .iter()
            .map(Uuid::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let parts: Vec<(String, String)> = session
            .sensor_parts()
            .into_iter()
            .map(|(id, words, _)| (id.to_string(), words))
            .collect();
        let mut dialog = ADD_SENSORS.dialog(&Map::new());
        dialog.ok_key = key!("dialog-add");
        for f in &mut dialog.fields {
            match &*f.name {
                "actuators" => {
                    f.options = vec![(ids.clone(), words.clone())];
                    f.value.clone_from(&ids);
                }
                "part" => {
                    f.options.clone_from(&parts);
                    f.value = part.to_string();
                }
                tick => f.value = at.iter().any(|v| position_word(v) == tick).to_string(),
            }
        }
        let out = self.open_dialog(Dialog::Form(dialog));
        self.refresh_sensor_adds();
        out
    }

    /// What the open Add sensors… form adds, read again from its fields (the line under its part): the preview of its
    /// `sensor.add`, or why it adds nothing.
    pub(crate) fn refresh_sensor_adds(&mut self) {
        let Some(Dialog::Form(form)) = &self.dialog else {
            return;
        };
        if form.action != ADD_SENSORS.action {
            return;
        }
        let params: Map<String, Value> = form
            .fields
            .iter()
            .map(|f| (f.name.to_string(), Value::String(f.value.clone())))
            .collect();
        let adds = self.sensor_adds(&params);
        self.state_mut().adds = Some(adds);
    }

    /// The sensors the Add sensors… form with the fields `params` would make, else why it makes none, in words.
    fn sensor_adds(&mut self, params: &Map<String, Value>) -> Result<Vec<(String, ew_api::Text)>, String> {
        let say = |out: Outcome| match out {
            Outcome::Failed { message } => message,
            Outcome::Refused { reason } => strings::render(&reason),
            Outcome::Done => String::new(),
        };
        let actuators = self.records_param(params, "actuators").map_err(say)?;
        let at = self.sensor_positions(params, &actuators).map_err(say)?;
        let part: Uuid = text_param(params, "part")
            .map_err(say)?
            .parse()
            .map_err(|_| self.missing_text("part"))?;
        let Some(project) = &mut self.project else {
            return Err(strings::text(key!("reason-no-project")).to_owned());
        };
        let cmd =
            (project.session.add_sensors_command(&actuators, &at, part)).map_err(|t| strings::render(&t))?;
        project
            .session
            .sensors_added(&cmd)
            .map_err(|e| say(crate::shell::tools::command_failed(&e, &Value::Null)))
    }

    /// The line under the part of the open Add sensors… form: "Adds -201B1 (retracted) and -201B2 (extended), part
    /// EW-GEN-CYS-1.", or why it adds nothing.
    pub(crate) fn sensor_adds_note(&self, form: &FormDialog) -> Option<String> {
        let part = form.fields.iter().find(|f| f.name == "part")?;
        let number = part
            .options
            .iter()
            .find(|(v, _)| *v == part.value)
            .and_then(|(_, words)| words.split(" (").next())
            .unwrap_or_default();
        match self.state().adds.as_ref()? {
            Ok(added) => Some(strings::format(
                key!("sensor-adds"),
                &[&added_words(added), number],
            )),
            Err(why) => Some(why.clone()),
        }
    }

    /// `fluid.draw_sensor {sensors, page?}` (Draw sensor -201B1 on an electrical page…, Wire instead…, doc 11 §3.4 rules
    /// 6 and 9): the electrical page `page` names or the one in front, else the form that asks which, then the first
    /// sensor's electrical symbol on the pointer; after each click the next sensor's, the HUD counting ("2 of 12"). A
    /// plugged sensor is unplugged first, one step with its toast. A sensor whose symbol is drawn or whose part has none
    /// is passed over; refused in words when that leaves none.
    pub(crate) fn act_fluid_draw_sensor(&mut self, p: &Map<String, Value>) -> Outcome {
        let sensors = or_return!(self.records_param(p, "sensors"));
        self.end_sensor_run();
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let mut todo: Vec<(Uuid, Uuid, String)> = Vec::new();
        let mut unplug: Vec<SensorFacts> = Vec::new();
        for s in &sensors {
            let Some(facts) = session.sensor_facts(*s) else {
                return Outcome::refused(key!("reason-sensor-not-mounted"));
            };
            let why = match (&facts.electrical, &facts.drawn) {
                (None, _) => Some(strings::format(
                    key!("reason-sensor-no-electrical"),
                    &[&facts.tag],
                )),
                (Some(_), Some(place)) => {
                    Some(strings::format(key!("reason-sensor-drawn"), &[&facts.tag, place]))
                }
                _ => None,
            };
            match (why, facts.electrical) {
                (Some(why), _) if sensors.len() == 1 => return Outcome::Failed { message: why },
                (None, Some(electrical)) => {
                    todo.push((facts.sensor, electrical, facts.tag.clone()));
                    if matches!(facts.connection, SensorConnection::Plugged { .. }) {
                        unplug.push(facts);
                    }
                }
                _ => {}
            }
        }
        let Some((_, first, tag)) = todo.first().cloned() else {
            return Outcome::refused(key!("reason-sensor-none-to-draw"));
        };
        if !unplug.is_empty() {
            let out = self.unplug(&unplug);
            if out != Outcome::Done {
                return out;
            }
        }
        let ids = todo
            .iter()
            .map(|(s, _, _)| s.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let tags: Vec<String> = todo.iter().map(|(_, _, t)| t.clone()).collect();
        let what = strings::format(key!("sensor-draw-what"), &[&strings::and_list(&tags)]);
        let out = self.arm_on_electrical_page(
            p,
            &DRAW_SENSOR,
            (ids, first),
            what,
            key!("reason-no-electrical-page-sensor"),
        );
        if out != Outcome::Done || self.tool().name() != "place" {
            return out;
        }
        self.state_mut().drawing = todo.iter().map(|(s, _, _)| *s).collect();
        self.state_mut().drawing_total = todo.len();
        let folio = self.current_folio().unwrap_or_default().to_owned();
        self.notify(strings::format(key!("toast-sensor-draw"), &[&tag, &folio]), false);
        Outcome::Done
    }

    /// After every action: while Draw sensor… has sensors waiting, the one on the pointer placed brings the next one's
    /// electrical symbol to the pointer; another tool, Escape or the last placed ends the run.
    pub(crate) fn next_sensor(&mut self) {
        let Some(&head) = self.state().drawing.first() else {
            return;
        };
        let drawn = |s: &Self, sensor: Uuid| {
            s.project_session()
                .and_then(|session| session.sensor_facts(sensor))
                .is_none_or(|f| f.drawn.is_some() || f.electrical.is_none())
        };
        if !drawn(self, head) {
            if self.tool().name() != "place" {
                self.end_sensor_run();
            }
            return;
        }
        self.state_mut().drawing.remove(0);
        while let Some(&next) = self.state().drawing.first() {
            let electrical = self
                .project_session()
                .and_then(|s| s.sensor_facts(next))
                .filter(|f| f.drawn.is_none())
                .and_then(|f| f.electrical);
            let Some(function) = electrical else {
                self.state_mut().drawing.remove(0);
                continue;
            };
            let pick = Map::from_iter([("function".to_owned(), Value::String(function.to_string()))]);
            if run_handler!(self, "place.pick", &pick) != Outcome::Done {
                break;
            }
            return;
        }
        self.end_sensor_run();
    }

    /// Ends Draw sensor…'s run of sensors.
    fn end_sensor_run(&mut self) {
        let state = self.state_mut();
        state.drawing.clear();
        state.drawing_total = 0;
    }

    /// Where Draw sensor…'s run stands, for the HUD: the sensor on the pointer and how many the run has ("2 of 12");
    /// `None` without a run of several.
    pub(crate) fn sensor_count(&self) -> Option<(usize, usize)> {
        let state = self.state();
        let total = state.drawing_total;
        (total > 1 && !state.drawing.is_empty()).then(|| (total - state.drawing.len() + 1, total))
    }

    /// `fluid.plug_sensor {sensors, input?, station?}` (Plug into an input…, Plug in instead…, the Actuator table's Plug
    /// into inputs of -201K1, doc 11 §3.4 rules 7 and 9): with `station` the sensors not connected into its free inputs
    /// in their order, a Bulk card previewing it; else the one sensor into the input `input` (its channel), else into
    /// the one the window's list chooses (the free inputs, the driving station's first, the first chosen; headless the
    /// first). A sensor drawn on an electrical page has its drawing deleted in the same step, which a Bulk card
    /// previews.
    pub(crate) fn act_fluid_plug_sensor(&mut self, p: &Map<String, Value>) -> Outcome {
        let action = PLUG_SENSOR.action;
        let sensors = or_return!(self.records_param(p, "sensors"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        if p.contains_key("station") {
            let station = or_return!(self.record_param(p, "station"));
            return match session.plug_into_station(&sensors, station) {
                Ok((cmd, _)) => self.preview_bulk(&cmd),
                Err(reason) => Outcome::Refused { reason },
            };
        }
        let [sensor] = sensors.as_slice() else {
            return Outcome::refused(key!("reason-sensor-plug-one"));
        };
        let Some(facts) = session.sensor_facts(*sensor) else {
            return Outcome::refused(key!("reason-sensor-not-mounted"));
        };
        let choices = session.sensor_inputs(*sensor);
        let input = match text_param(p, "input") {
            Err(e) => return e,
            Ok(t) if !t.is_empty() => match t.parse::<Uuid>() {
                Ok(u) => u,
                Err(_) => return self.form_done(action, failed(key!("error-bad-param"), &["input"])),
            },
            Ok(_) => {
                let Some(first) = choices.first() else {
                    return Outcome::refused(key!("reason-sensor-no-free-input"));
                };
                if self.mode == Mode::Gui && !self.in_form_of(action) {
                    let mut dialog = PLUG_SENSOR.dialog(&Map::new());
                    dialog.ok_key = key!("dialog-plug");
                    for f in &mut dialog.fields {
                        if f.name == "sensors" {
                            f.options = vec![(sensor.to_string(), facts.tag.clone())];
                            f.value = sensor.to_string();
                        } else {
                            f.options = choices
                                .iter()
                                .map(|c| {
                                    let words = strings::format(
                                        key!("sensor-input-choice"),
                                        &[&c.address, &c.station_tag],
                                    );
                                    (c.channel.to_string(), words)
                                })
                                .collect();
                            f.value = first.channel.to_string();
                        }
                    }
                    return self.open_dialog(Dialog::Form(dialog));
                }
                first.channel
            }
        };
        let undraw = facts.drawn.is_some();
        let cmd = ConnectSensors {
            sensors: vec![SensorPlug {
                sensor: Id::from_uuid(*sensor),
                input: Some(Id::from_uuid(input)),
            }],
            undraw,
        };
        if undraw {
            let out = self.preview_bulk(&cmd);
            return self.form_done(action, out);
        }
        let words = choices
            .iter()
            .find(|c| c.channel == input)
            .map(|c| strings::format(key!("sensor-input-choice"), &[&c.address, &c.station_tag]))
            .unwrap_or_default();
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            let text = strings::format(key!("toast-sensor-plugged"), &[&facts.tag, &words]);
            self.notify(text, true);
        }
        self.form_done(action, out)
    }

    /// `fluid.unplug_sensor {sensors}` (Unplug): each sensor out of the input it is plugged into, one step; the toast
    /// says which from where ("Unplugged -201B2 from I4.1 of -201K1"). Refused in words for a sensor not plugged.
    pub(crate) fn act_fluid_unplug_sensor(&mut self, p: &Map<String, Value>) -> Outcome {
        let sensors = or_return!(self.records_param(p, "sensors"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let facts: Vec<SensorFacts> = sensors.iter().filter_map(|s| session.sensor_facts(*s)).collect();
        if facts.len() != sensors.len() {
            return Outcome::refused(key!("reason-sensor-not-mounted"));
        }
        self.unplug(&facts)
    }

    /// Unplugs the sensors `facts`, one step with its toast.
    fn unplug(&mut self, facts: &[SensorFacts]) -> Outcome {
        let cmd = ConnectSensors {
            sensors: facts
                .iter()
                .map(|f| SensorPlug {
                    sensor: Id::from_uuid(f.sensor),
                    input: None,
                })
                .collect(),
            undraw: false,
        };
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            let items: Vec<String> = facts
                .iter()
                .map(|f| match &f.connection {
                    SensorConnection::Plugged { address, station, .. } => strings::format(
                        key!("sensor-unplugged-item"),
                        &[
                            &f.tag,
                            &strings::format(key!("sensor-input-choice"), &[address, station]),
                        ],
                    ),
                    _ => f.tag.clone(),
                })
                .collect();
            let text = strings::format(key!("toast-sensor-unplugged"), &[&strings::and_list(&items)]);
            self.notify(text, true);
        }
        out
    }

    /// `fluid.delete_sensor {sensors}` (Delete sensor on an actuator's Sensors row): the sensors deleted, their mounts
    /// and their inputs' plugs with them, one step.
    pub(crate) fn act_fluid_delete_sensor(&mut self, p: &Map<String, Value>) -> Outcome {
        let sensors = or_return!(self.records_param(p, "sensors"));
        let cmd = DeleteSelection {
            targets: sensors
                .iter()
                .map(|s| TargetRef {
                    kind: KindName::Device,
                    id: Id::from_uuid(*s),
                })
                .collect(),
        };
        self.run_commit(&cmd)
    }
}

/// The tick of the Add sensors… form that position `v` (as the commands name it) stands for.
fn position_word(v: &Value) -> &str {
    match v {
        Value::String(s) => s,
        Value::Object(o) if o.contains_key("intermediate") => "intermediate",
        _ => "",
    }
}
