// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drive a cylinder… (doc 11 §7.1 rules 14 to 17): the Drive card in the Preview tab with its fields, its ghost on the
//! page, Next position and several valves taken one column after another, each column its own undo step. The card's
//! last choices live in the window (the fluid area's state), never in the project.
//!
//! Not here: the column's rules (`ew_derive::drive_column`); `valve.drive` (ew-commands); what the card offers, the
//! command it sends and its ghost (`ew_api::output::editing::drive`); the menus' entries (`shell/context_menu.rs`,
//! `actions/menu.rs`); the card's drawing (`preview.rs` of ew-ui).

use ew_api::commands::{DriveValve, SpeedParam};
use ew_api::output::{DriveGhost, DriveKind, DriveMade, DriveOffer, DrivePosition, Id, Uuid};
use ew_api::{CmdError, Submit};
use serde_json::{Map, Value, json};

use super::State;
use super::dialogs::FluidCardOrigin;
use crate::key;
use crate::properties::{Card, PendingEdit};
use crate::shell::navigation::bump;
use crate::shell::tools::Kept;
use crate::shell::whole::Area;
use crate::shell::{CardOrigin, Frame, Outcome, failed, string_param};
use crate::strings;
use crate::tools::{PreviewRefusal, PreviewState};

/// Where a column of the Drive card stands: a stand-alone valve, or a position of a valve terminal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveAt {
    /// A stand-alone valve.
    Valve(Uuid),
    /// A position of a valve terminal.
    Position {
        /// The terminal.
        terminal: Uuid,
        /// The module the position is on (the terminal itself without modules).
        module: Uuid,
        /// The position, 1-based.
        position: u32,
    },
}

impl DriveAt {
    /// `cmd` aimed here, its other choices kept.
    fn aim(self, cmd: &mut DriveValve) {
        match self {
            DriveAt::Valve(valve) => {
                cmd.valve = Some(Id::from_uuid(valve));
                (cmd.terminal, cmd.module, cmd.position) = (None, None, None);
            }
            DriveAt::Position {
                terminal,
                module,
                position,
            } => {
                cmd.valve = None;
                cmd.terminal = Some(Id::from_uuid(terminal));
                cmd.module = Some(Id::from_uuid(module));
                cmd.position = Some(position);
            }
        }
    }

    /// Where `cmd` aims.
    fn of(cmd: &DriveValve) -> Option<DriveAt> {
        if let Some(valve) = cmd.valve {
            return Some(DriveAt::Valve(valve.as_uuid()));
        }
        let terminal = cmd.terminal?;
        Some(DriveAt::Position {
            terminal: terminal.as_uuid(),
            module: cmd.module.unwrap_or(terminal).as_uuid(),
            position: cmd.position?,
        })
    }
}

/// The Sensors choices of the card in their order (rule 15), as `fluid.drive_set {sensors}` names them.
pub const SENSOR_CHOICES: [&str; 4] = ["none", "retracted", "extended", "both"];

/// The sensors' positions of the Sensors choice `word` ([`SENSOR_CHOICES`]), as `valve.drive` takes them.
fn sensors_of(word: &str) -> Option<Value> {
    Some(match word {
        "none" => json!([]),
        "retracted" => json!(["retracted"]),
        "extended" => json!(["extended"]),
        "both" => json!(["retracted", "extended"]),
        _ => return None,
    })
}

/// The Function of the next column (rule 16): a whole number at its end one up, its digits' width kept ("Clamp 1" →
/// "Clamp 2", "Clamp 09" → "Clamp 10"); a text without one stays.
pub fn count_on(text: &str) -> String {
    let digits = text.chars().rev().take_while(char::is_ascii_digit).count();
    let (head, tail) = text.split_at(text.len() - digits);
    match tail.parse::<u64>().ok().and_then(|n| n.checked_add(1)) {
        Some(n) => format!("{head}{n:0digits$}"),
        None => text.to_owned(),
    }
}

/// What the Drive card shows (doc 11 §7.1 rule 15): its choices, the lists it offers, where Next position goes and the
/// column's ghost.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DriveCard {
    /// The choices, as `valve.drive` takes them (without its library documents).
    pub cmd: DriveValve,
    /// The valve terminal and its tag; `None` for a stand-alone valve.
    pub terminal: Option<(Uuid, String)>,
    /// The stand-alone valve's tag, which the lead names.
    pub valve: String,
    /// The Position list: the terminal's positions, or the selected ones (rule 17).
    pub positions: Vec<DrivePosition>,
    /// The valves an empty position is filled with (copy ID, words), the one used last for this terminal first; empty
    /// unless the position is empty.
    pub valves: Vec<(Uuid, String)>,
    /// The actuators and the speed controls offered, the ones used last first, then the project's, then the
    /// libraries' with My parts first.
    pub offers: Vec<DriveOffer>,
    /// The sensor parts (copy ID, words), the one used last first.
    pub sensor_parts: Vec<(Uuid, String)>,
    /// The project's locations (node, `+FLD`) in structure order, where the actuator and its flow controls may stand
    /// (rule 20); empty in a project without one, whose card shows no Location.
    pub locations: Vec<(Uuid, String)>,
    /// Several selected (rule 17): the columns in their order; one entry or none for a single column.
    pub queue: Vec<DriveAt>,
    /// Where this column stands in [`Self::queue`].
    pub step: usize,
    /// Why Exhaust throttles cannot be chosen (on a terminal, an exhaust port taken); `None` where they can.
    pub throttles: Option<ew_api::Text>,
    /// Where Next position goes, or why it is greyed.
    pub next: Result<DriveAt, ew_api::Text>,
    /// The column's ghost on its page; `None` where no column can be drawn.
    pub ghost: Option<DriveGhost>,
    /// What the Details say before Apply (rule 13): what the column adds, then what becomes of its valve; empty where
    /// the column is refused.
    pub details: Vec<ew_api::Text>,
}

impl DriveCard {
    /// The actuators offered under their headings (Cylinders, Grippers, Swivel units), each heading with its entries
    /// in the card's order; a heading without one left out.
    pub fn actuators(&self) -> Vec<(String, Vec<&DriveOffer>)> {
        [
            (DriveKind::Cylinder, key!("drive-heading-cylinders")),
            (DriveKind::Gripper, key!("drive-heading-grippers")),
            (DriveKind::Swivel, key!("drive-heading-swivel")),
        ]
        .into_iter()
        .map(|(kind, heading)| {
            let offers = self.offers.iter().filter(|o| o.kind == kind).collect::<Vec<_>>();
            (strings::text(heading).to_owned(), offers)
        })
        .filter(|(_, offers)| !offers.is_empty())
        .collect()
    }

    /// The parts the chosen speed control offers: the one-way flow controls or the throttles; none for Speed None.
    pub fn speed_parts(&self) -> Vec<&DriveOffer> {
        let kind = match self.cmd.speed {
            SpeedParam::None => return Vec::new(),
            SpeedParam::FlowControls => DriveKind::FlowControl,
            SpeedParam::ExhaustThrottles => DriveKind::Throttle,
        };
        self.offers.iter().filter(|o| o.kind == kind).collect()
    }

    /// The chosen actuator's offer.
    pub fn actuator(&self) -> Option<&DriveOffer> {
        let part = self.cmd.actuator?.as_uuid();
        self.offers.iter().find(|o| o.part == part)
    }

    /// Whether Extends with shows: the actuator has two ports a valve drives.
    pub fn extends_shown(&self) -> bool {
        self.actuator().is_none_or(|a| a.ports != 1)
    }

    /// The Sensors choice now, an index into [`SENSOR_CHOICES`].
    pub fn sensors(&self) -> usize {
        let now = serde_json::to_value(&self.cmd.sensors).unwrap_or(Value::Null);
        SENSOR_CHOICES
            .iter()
            .position(|w| sensors_of(w).as_ref() == Some(&now))
            .unwrap_or(0)
    }

    /// The position of the column, in the Position list.
    pub fn position(&self) -> Option<&DrivePosition> {
        let (module, position) = (self.cmd.module?.as_uuid(), self.cmd.position?);
        self.positions
            .iter()
            .find(|p| p.module == module && p.position == position)
    }

    /// A position of the Position list in words: "3 · -201K1-Q3 · Spare", "5 · empty", "4 · blanking plate".
    pub fn position_words(p: &DrivePosition) -> String {
        let holds = if p.blank {
            strings::text(key!("canvas-position-blank")).to_owned()
        } else if p.valve.is_none() {
            strings::text(key!("canvas-position-empty")).to_owned()
        } else {
            p.tag.clone()
        };
        [p.position.to_string(), holds, p.function.clone()]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// What the lead says after the Position list: "of -201K1", with several selected "of -201K1 · 1 of 4"; for a
    /// stand-alone valve its tag.
    pub fn lead(&self) -> String {
        let at = match &self.terminal {
            Some((_, tag)) => strings::format(key!("drive-of"), &[tag]),
            None => self.valve.clone(),
        };
        if self.queue.len() < 2 {
            return at;
        }
        let step = strings::format(
            key!("drive-step"),
            &[&(self.step + 1).to_string(), &self.queue.len().to_string()],
        );
        format!("{at} \u{b7} {step}")
    }
}

/// The Drive card's ghost on a canvas (rule 15), in sheet nm: what [`crate::shell::Whole::drive_marks`] gives the
/// canvas to draw.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DriveMarks {
    /// The column's symbols and tubes, drawn in the ghost token.
    pub lines: Vec<Vec<(i64, i64)>>,
    /// Without an actuator, the column's frame, drawn dashed; empty otherwise.
    pub frame: Vec<(i64, i64)>,
    /// What a column that does not fit would cross, outlined in the conflict token.
    pub crossed: Vec<Vec<(i64, i64)>>,
    /// Its parts outside the drawing area, hatched: each its two corners.
    pub outside: Vec<((i64, i64), (i64, i64))>,
    /// The chip: its point (the actuator's top-left corner, else the frame's) and its words.
    pub chip: Option<((i64, i64), String)>,
}

/// The fields of `fluid.drive_set` that name a part, as `valve.drive` names them.
const PART_FIELDS: [&str; 4] = ["fill", "actuator", "speed_part", "sensor_part"];

/// The fields of `fluid.drive_set` that take a text, empty for none.
const TEXT_FIELDS: [&str; 3] = ["function", "cycles", "load"];

impl Area<State> {
    /// `fluid.drive {valve?, terminal?, module?, position?, range?}` (Drive a cylinder…, doc 11 §7.1 rule 14): the Drive
    /// card on valve `valve`, on position `position` of `terminal` (on its `module`; an empty one filled, Fill and drive
    /// a cylinder…), on the station view's marked range (`range`), else on the selected valves. Several give one column
    /// after another (rule 17), those that cannot drive left out while one can.
    pub(crate) fn act_fluid_drive(&mut self, p: &Map<String, Value>) -> Outcome {
        let all = or_return!(self.drive_targets(p));
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let mut positions: std::collections::BTreeMap<Uuid, Vec<DrivePosition>> = Default::default();
        let mut free = |at: &DriveAt| match at {
            DriveAt::Valve(v) => session.drive_blocker(*v).is_none(),
            DriveAt::Position {
                terminal,
                module,
                position,
            } => positions
                .entry(*terminal)
                .or_insert_with(|| session.drive_positions(*terminal))
                .iter()
                .find(|p| p.module == *module && p.position == *position)
                .is_none_or(|p| p.reason.is_none()),
        };
        let mut queue: Vec<DriveAt> = all.iter().filter(|at| free(at)).copied().collect();
        if queue.is_empty() {
            // None can: the card on the first says why.
            queue = all.into_iter().take(1).collect();
        }
        let Some(&first) = queue.first() else {
            return Outcome::refused(key!("reason-drive-select-valve"));
        };
        let mut cmd = DriveValve::default();
        first.aim(&mut cmd);
        let card = DriveCard {
            cmd,
            terminal: None,
            valve: String::new(),
            positions: Vec::new(),
            valves: Vec::new(),
            offers: Vec::new(),
            sensor_parts: Vec::new(),
            locations: Vec::new(),
            queue,
            step: 0,
            throttles: None,
            next: Err(ew_api::Text::bare("")),
            ghost: None,
            details: Vec::new(),
        };
        // The view the person had, back when the card closes; a card opened over it keeps the first.
        if !self.drive_open() {
            let g = self.area.as_ref().map_or(0, |a| a.focused);
            self.state_mut().drive_back = self
                .canvas_of(g)
                .map(|c| (g, c.page().tables.page, c.viewport(), c.pane()));
        }
        self.show_drive(card, true)
    }

    /// Whether the Drive card is open.
    fn drive_open(&self) -> bool {
        matches!(
            self.property_grid.card().map(|c| &c.origin),
            Some(CardOrigin::Fluid(FluidCardOrigin::Drive(_)))
        )
    }

    /// The page view the person had before the Drive card moved it, back once the card has closed (Cancel, the Apply
    /// that ends it, its tab closed), on the same page: its zoom, and its top left where it was, so that the room the
    /// card's tab gives back opens below it.
    pub(in crate::shell) fn drive_view_back(&mut self) {
        let Some((g, page, was, pane)) = self.state_mut().drive_back.take() else {
            return;
        };
        let Some(c) = self.canvas_mut(g).filter(|c| c.page().tables.page == page) else {
            return;
        };
        let k = c.points_per_nm() / c.zoom() * was.zoom;
        let now = c.pane();
        let half = |d: f64| (d / 2.0 / k).round() as i64;
        let centre = (
            was.centre.0 + half(now.0 - pane.0),
            was.centre.1 + half(now.1 - pane.1),
        );
        c.set_viewport(&crate::canvas::Viewport { centre, ..was });
    }

    /// Where `fluid.drive` opens the card: its `valve` (on a terminal, its position), its `terminal`'s `position`, the
    /// station view's marked range, else the selected valves top to bottom, then left to right.
    fn drive_targets(&self, p: &Map<String, Value>) -> Result<Vec<DriveAt>, Outcome> {
        if p.contains_key("valve") {
            return Ok(vec![self.drive_at(self.record_param(p, "valve")?)]);
        }
        if p.contains_key("terminal") {
            let terminal = self.record_param(p, "terminal")?;
            let module = match p.contains_key("module") {
                true => self.record_param(p, "module")?,
                false => terminal,
            };
            let Some(position) = p
                .get("position")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
            else {
                return Err(failed(key!("error-missing-param"), &["position"]));
            };
            return Ok(vec![DriveAt::Position {
                terminal,
                module,
                position,
            }]);
        }
        if p.get("range").and_then(Value::as_bool) == Some(true) {
            let tab = self.station_tab();
            let (Some(terminal), Some(view)) = (tab.and_then(|t| t.station), self.shown_rack()) else {
                return Err(Outcome::refused(key!("reason-rack-closed")));
            };
            let range = crate::area::rack_range(&view, tab.and_then(|t| t.cursor), tab.and_then(|t| t.to));
            return Ok(range
                .into_iter()
                .map(|(module, position)| DriveAt::Position {
                    terminal,
                    module,
                    position,
                })
                .collect());
        }
        Ok(self.drive_selected())
    }

    /// Where valve `valve` drives from: its terminal's position, else the valve itself.
    fn drive_at(&self, valve: Uuid) -> DriveAt {
        match self.project_session().and_then(|s| s.drive_place(valve)) {
            Some((terminal, module, position)) => DriveAt::Position {
                terminal,
                module,
                position,
            },
            None => DriveAt::Valve(valve),
        }
    }

    /// The selected valves where a column is driven from (rule 17), top to bottom, then left to right on the page.
    pub(crate) fn drive_selected(&self) -> Vec<DriveAt> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let reps = self.canvas().map(|c| &c.page().tables.reps);
        let mut valves: Vec<((i64, i64), Uuid)> = self
            .selected_devices()
            .into_iter()
            .filter(|d| session.is_drive_valve(*d))
            .map(|d| {
                let at = reps
                    .and_then(|reps| reps.iter().find(|r| r.device == Some(d)))
                    .map_or((i64::MAX, i64::MAX), |r| (r.pos.1, r.pos.0));
                (at, d)
            })
            .collect();
        valves.sort();
        valves.into_iter().map(|(_, v)| self.drive_at(v)).collect()
    }

    /// The open Drive card.
    fn drive_card(&self) -> Option<DriveCard> {
        match &self.property_grid.card()?.origin {
            CardOrigin::Fluid(FluidCardOrigin::Drive(d)) => Some((**d).clone()),
            _ => None,
        }
    }

    /// `fluid.drive_part_new {list}` (New part…, last in the Drive card's Actuator, Flow control or Throttle and Sensor
    /// part lists, rule 15): Parts opens on the cards that make such a part, the actuator at its Pneumatics cards, the
    /// speed part at Flow or check valve, the sensor at Sensor; its Save returns to the card with the part chosen in
    /// that list by its copy (`Origin::Drive`), Back without it.
    pub(crate) fn act_fluid_drive_part_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(drive) = self.drive_card() else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let (field, list, (start, kind)) = match string_param(p, "list") {
            Ok(Some("actuator")) => ("actuator", key!("drive-actuator"), ("group", "pneumatics")),
            Ok(Some("speed_part")) if drive.cmd.speed == SpeedParam::ExhaustThrottles => {
                ("speed_part", key!("drive-throttle"), ("start", "flow"))
            }
            Ok(Some("speed_part")) => ("speed_part", key!("drive-flow-control"), ("start", "flow")),
            Ok(Some("sensor_part")) => ("sensor_part", key!("drive-sensor-part"), ("start", "sensor")),
            Ok(_) => return failed(key!("error-bad-param"), &["list"]),
            Err(e) => return e,
        };
        let out = self.dispatch("parts.new", &json!({ start: kind }));
        if out == Outcome::Done
            && let Some(place) = self.parts_place.as_deref_mut()
        {
            place.origin = crate::shell::parts_place_state::Origin::Drive { field, list };
        }
        out
    }

    /// `fluid.drive_set {position?, module?, fill?, actuator?, extends?, speed?, speed_part?, sensors?, sensor_part?,
    /// location?, function?, cycles?, load?}` (a field of the Drive card, rule 15): the choices given, the card previewed
    /// again with them and its ghost redrawn. `position` (on `module`) is another position of the Position list; a part
    /// by its copy ID; `sensors` one of [`SENSOR_CHOICES`]; `location` as the Location list names it (`+FLD`); an empty
    /// text none.
    pub(crate) fn act_fluid_drive_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(mut drive) = self.drive_card() else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let mut retarget = false;
        if let Some(n) = p.get("position") {
            let Some(n) = n.as_u64().and_then(|n| u32::try_from(n).ok()) else {
                return failed(key!("error-bad-param"), &["position"]);
            };
            let module = match p.contains_key("module") {
                true => Some(or_return!(self.record_param(p, "module"))),
                false => None,
            };
            let (Some((terminal, _)), Some(row)) = (
                &drive.terminal,
                drive
                    .positions
                    .iter()
                    .find(|r| r.position == n && module.is_none_or(|m| m == r.module)),
            ) else {
                return failed(key!("error-bad-param"), &["position"]);
            };
            let at = DriveAt::Position {
                terminal: *terminal,
                module: row.module,
                position: n,
            };
            match drive.queue.iter().position(|q| *q == at) {
                Some(i) => drive.step = i,
                None => (drive.queue, drive.step) = (Vec::new(), 0),
            }
            at.aim(&mut drive.cmd);
            retarget = true;
        }
        let Ok(Value::Object(mut fields)) = serde_json::to_value(&drive.cmd) else {
            return Outcome::Done;
        };
        for (name, value) in p {
            let name = name.as_str();
            if PART_FIELDS.contains(&name) {
                let part = match value {
                    Value::Null => Value::Null,
                    Value::String(s) if s.is_empty() => Value::Null,
                    _ => {
                        let part = or_return!(self.record_param(p, name));
                        if !self.drive_offers_part(&drive, name, part) {
                            return Outcome::refused(key!("reason-drive-part"));
                        }
                        json!(part.to_string())
                    }
                };
                fields.insert(name.to_owned(), part);
                retarget |= name == "fill";
            } else if TEXT_FIELDS.contains(&name) {
                // A duty typed as a number is its text; one typed that reads two ways is refused, as in Properties.
                if name != "function"
                    && let Some(typed) = value.as_str()
                    && let Some(session) = self.project_session()
                    && let Some(why) = ew_api::output::two_readings(typed, session.decimal_comma())
                {
                    return Outcome::Failed {
                        message: crate::shell::tools::rejected_words(&why),
                    };
                }
                let text = match value {
                    Value::Number(n) => n.to_string(),
                    _ => or_return!(string_param(p, name))
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                };
                match text.is_empty() {
                    true => fields.remove(name),
                    false => fields.insert(name.to_owned(), json!(text)),
                };
            } else if name == "sensors" {
                let Some(at) = value.as_str().and_then(sensors_of) else {
                    return failed(key!("error-bad-param"), &["sensors"]);
                };
                fields.insert(name.to_owned(), at);
            } else if name == "location" {
                let id = match self.structure_node("location", value.as_str().unwrap_or_default()) {
                    Ok(id) => id,
                    Err(message) => return Outcome::Failed { message },
                };
                fields.insert(name.to_owned(), json!(id.to_string()));
            } else if ["extends", "speed"].contains(&name) {
                fields.insert(name.to_owned(), value.clone());
            }
        }
        drive.cmd = match serde_json::from_value(Value::Object(fields)) {
            Ok(cmd) => cmd,
            Err(_) => return failed(key!("error-bad-param"), &["extends, speed"]),
        };
        self.show_drive(drive, retarget)
    }

    /// Whether the list of field `name` ([`PART_FIELDS`]) of the card `drive` offers `part`, the lists read again: a
    /// part made since the card was shown is in them.
    fn drive_offers_part(&self, drive: &DriveCard, name: &str, part: Uuid) -> bool {
        let Some(session) = self.project_session() else {
            return false;
        };
        let speed = |k: DriveKind| matches!(k, DriveKind::FlowControl | DriveKind::Throttle);
        match name {
            "sensor_part" => session.sensor_parts().iter().any(|(id, ..)| *id == part),
            // The valves an empty position is filled with, which go with the position chosen.
            "fill" => drive.valves.iter().any(|(id, _)| *id == part),
            _ => (session.drive_offers(strings::rule_language()).iter())
                .any(|o| o.part == part && speed(o.kind) == (name == "speed_part")),
        }
    }

    /// `fluid.drive_next` (Next position, Ctrl+Enter, rule 16): the column placed, the card again on the terminal's
    /// next free position with every choice kept but the Function, which counts on ([`count_on`]); with several selected
    /// on the next of them (rule 17). Greyed with its reason where there is none.
    pub(crate) fn act_fluid_drive_next(&mut self) -> Outcome {
        let Some(card) = self.property_grid.card.take() else {
            return Outcome::refused(key!("reason-no-card"));
        };
        self.place_drive(card, true)
    }

    /// Apply on the Drive card (rule 17): the column placed; with several selected the card goes on to the next of
    /// them, else it closes.
    pub(in crate::shell) fn apply_drive_card(&mut self, card: Card) -> Outcome {
        self.place_drive(card, false)
    }

    /// Places the column of `card`, one undo step with its toast, then shows the card again where Next position
    /// (`next`) or the next selected one goes. A refused card stays with its reason; a stale one is previewed again.
    fn place_drive(&mut self, card: Card, next: bool) -> Outcome {
        let CardOrigin::Fluid(FluidCardOrigin::Drive(drive)) = &card.origin else {
            self.property_grid.card = Some(card);
            return Outcome::refused(key!("reason-no-card"));
        };
        let mut drive = (**drive).clone();
        let to = match (next, drive.queue.get(drive.step + 1)) {
            (true, _) => match &drive.next {
                Ok(at) => Some(*at),
                Err(reason) => {
                    let reason = reason.clone();
                    self.property_grid.card = Some(card);
                    return Outcome::Refused { reason };
                }
            },
            (false, at) => at.copied(),
        };
        if let Some(message) = card.preview.refusal_words() {
            self.property_grid.card = Some(card);
            return Outcome::Failed { message };
        }
        if self.revision() != Some(card.preview.base_rev) {
            return self.show_drive(drive, true);
        }
        let Card { preview, edit, .. } = card;
        let closes = (self.project_session().zip(preview.result.as_ref().ok()))
            .map(|(s, p)| s.closed_by(p))
            .unwrap_or_default();
        let out = self.commit(&edit.command, Kept::Card(preview, None));
        if out != Outcome::Done {
            return out;
        }
        self.state_mut().drive = Some(drive.cmd.clone());
        self.notify_closed(&closes);
        let said = self.tools.commit_notices.join(" ");
        if !said.is_empty() {
            self.notify(said, true);
        }
        let Some(at) = to else {
            self.drive_view_back();
            return Outcome::Done;
        };
        match drive.queue.iter().position(|q| *q == at) {
            Some(i) => drive.step = i,
            None => (drive.queue, drive.step) = (Vec::new(), 0),
        }
        drive.cmd.function = drive.cmd.function.as_deref().map(count_on);
        at.aim(&mut drive.cmd);
        self.show_drive(drive, true)
    }

    /// Shows the Drive card `drive` (rule 15), its lists read again: with `retarget` (another position or valve) also
    /// its positions, the valves of an empty position, Exhaust throttles' reason and where Next position goes, and the
    /// page view on the column's page. Each list's first entry is chosen where its choice is none or not offered; its
    /// column is previewed and its ghost drawn.
    fn show_drive(&mut self, mut drive: DriveCard, retarget: bool) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let Some(at) = DriveAt::of(&drive.cmd) else {
            return Outcome::refused(key!("reason-drive-select-valve"));
        };
        let last = self.state().drive.clone().unwrap_or_default();
        // The valves a position is filled with, the one used last for this terminal first.
        let fills: Vec<(Uuid, String)> = match (retarget, at) {
            (true, DriveAt::Position { terminal, .. }) => {
                let used = (last.terminal.map(|t| t.as_uuid()) == Some(terminal))
                    .then_some(last.fill)
                    .flatten()
                    .map(|f| f.as_uuid());
                let valves: Vec<Uuid> = self
                    .catalogue()
                    .map(|c| {
                        (c.parts.iter())
                            .filter(|p| p.terminal_valve && p.cell_symbol)
                            .map(|p| p.copy)
                            .collect()
                    })
                    .unwrap_or_default();
                let mut fills = self
                    .project_session()
                    .map(|s| s.drive_fills(&valves, strings::rule_language()))
                    .unwrap_or_default();
                fills.sort_by_key(|(id, _)| Some(*id) != used);
                fills
            }
            _ => std::mem::take(&mut drive.valves),
        };
        let submit = Submit::from(Frame::origin_of(self.mode, self.person, &self.origin_file));
        let frame: &mut Frame = self;
        let calls = &frame.calls;
        let Some(project) = &mut frame.project else {
            return Outcome::Done;
        };
        let session = &mut project.session;
        if retarget {
            drive.valve = String::new();
            drive.terminal = None;
            drive.positions = Vec::new();
            match at {
                DriveAt::Valve(v) => drive.valve = session.device_tag(v).unwrap_or_default(),
                DriveAt::Position { terminal, .. } => {
                    let tag = session.device_tag(terminal).unwrap_or_default();
                    drive.terminal = Some((terminal, tag));
                    drive.positions = session.drive_positions(terminal);
                    // Several selected: the Position list lists them (rule 17).
                    if drive.queue.len() > 1 {
                        let queue = &drive.queue;
                        drive.positions.retain(|p| {
                            queue.contains(&DriveAt::Position {
                                terminal,
                                module: p.module,
                                position: p.position,
                            })
                        });
                    }
                }
            }
            let empty = drive.position().is_some_and(|p| p.valve.is_none() && !p.blank);
            drive.valves = if empty { fills } else { Vec::new() };
        } else {
            drive.valves = fills;
        }
        // The lists, the ones used last first (a stable sort keeps the rest in their order).
        let used = [last.actuator, last.speed_part].map(|p| p.map(|p| p.as_uuid()));
        drive.offers = session.drive_offers(strings::rule_language());
        drive.offers.sort_by_key(|o| !used.contains(&Some(o.part)));
        drive.sensor_parts = session
            .sensor_parts()
            .into_iter()
            .map(|(id, words, _)| (id, words))
            .collect();
        let used = last.sensor_part.map(|p| p.as_uuid());
        drive.sensor_parts.sort_by_key(|(id, _)| Some(*id) != used);
        // Each list's choice: kept while offered, else its first entry; a part the column does not take is none, so
        // that no library document it does not use enters the project.
        let first_of = |kinds: &[DriveKind], now: Option<Uuid>, offers: &[DriveOffer]| {
            let of = |o: &&DriveOffer| kinds.contains(&o.kind);
            offers
                .iter()
                .filter(of)
                .find(|o| Some(o.part) == now)
                .or_else(|| offers.iter().find(of))
                .map(|o| Id::from_uuid(o.part))
        };
        let actuators = [DriveKind::Cylinder, DriveKind::Gripper, DriveKind::Swivel];
        drive.cmd.actuator = first_of(&actuators, drive.cmd.actuator.map(|p| p.as_uuid()), &drive.offers);
        let speed_kind = match drive.cmd.speed {
            SpeedParam::None => None,
            SpeedParam::FlowControls => Some(DriveKind::FlowControl),
            SpeedParam::ExhaustThrottles => Some(DriveKind::Throttle),
        };
        drive.cmd.speed_part =
            speed_kind.and_then(|k| first_of(&[k], drive.cmd.speed_part.map(|p| p.as_uuid()), &drive.offers));
        drive.cmd.sensor_part = if drive.cmd.sensors.is_empty() {
            None
        } else {
            let now = drive.cmd.sensor_part.map(|p| p.as_uuid());
            drive
                .sensor_parts
                .iter()
                .find(|(id, _)| Some(*id) == now)
                .or(drive.sensor_parts.first())
                .map(|(id, _)| Id::from_uuid(*id))
        };
        drive.cmd.fill = match drive.valves.as_slice() {
            [] => None,
            valves => {
                let now = drive.cmd.fill.map(|p| p.as_uuid());
                let id = valves
                    .iter()
                    .find(|(id, _)| Some(*id) == now)
                    .unwrap_or(&valves[0])
                    .0;
                Some(Id::from_uuid(id))
            }
        };
        // Rule 20: the location chosen, else the one a new actuator takes; kept through the columns that follow.
        drive.locations = session.layout_locations();
        let held = |l: &Uuid| drive.locations.iter().any(|(id, _)| id == l);
        drive.cmd.location = (drive.cmd.location.map(|l| l.as_uuid()).filter(held))
            .or_else(|| session.drive_location(&drive.cmd))
            .map(Id::from_uuid);
        if retarget {
            drive.throttles = session.drive_throttles_blocker(&drive.cmd);
            drive.next = drive_next(&drive, at);
        }
        // The column previewed, its refusal the card's lead, its ghost drawn.
        bump(calls, |c| c.preview_with += 1);
        let composed = session.drive_command(drive.cmd.clone());
        let result = match &composed {
            Ok(cmd) => session.preview_with(cmd, submit),
            Err(text) => Err(CmdError::rejected("valve.drive", text.clone())),
        };
        drive.ghost = session.drive_ghost(&drive.cmd, result.as_ref().ok());
        let made = result.as_ref().ok().map(|p| session.drive_made(&drive.cmd, p));
        let derived = result
            .as_ref()
            .map(|p| session.derived_diff(p))
            .unwrap_or_default();
        let changes = result.as_ref().map_or(0, |p| p.diff().len());
        let Ok(command) = composed.or_else(|_| ew_api::AnyCommand::of(&drive.cmd)) else {
            return Outcome::Done;
        };
        drive.details = made.map(|m| self.drive_details(&m)).unwrap_or_default();
        let page = drive.ghost.as_ref().map(|g| g.page);
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: command.params.clone(),
                name: command.name.clone(),
                result: result.map_err(PreviewRefusal::command),
                derived,
            },
            edit: PendingEdit::for_command(command),
            targets: changes,
            changes,
            reason: key!("reason-drive"),
            origin: CardOrigin::Fluid(FluidCardOrigin::Drive(Box::new(drive))),
            page_delete: None,
        });
        // The page view follows the column (rule 15): its page, and the column in view; a refused one, its valve.
        if retarget {
            if let Some(page) = page
                && self.canvas().map(|c| c.page().tables.page) != Some(page)
            {
                self.show_page_by_id(&page.to_string());
            }
            if let Some(g) = self.area.as_ref().map(|a| a.focused) {
                self.drive_in_view(g);
            }
        }
        Outcome::Done
    }

    /// Brings what the Drive card shows on canvas `group` into its view ([`Self::drive_view`], rule 15), clear of the
    /// HUD that floats over the pane's foot: a rectangle that reaches into the pane's lowest tenth (the margin the grid
    /// cursor keeps, [`crate::canvas::AUTO_PAN_INSET`]) is centred. When the card opens, and when its pane changes;
    /// once the card has closed without Cancel or Apply (its tab closed), the view it moved comes back.
    pub(crate) fn drive_in_view(&mut self, group: usize) {
        if !self.drive_open() {
            return self.drive_view_back();
        }
        let Some((lo, hi)) = self.drive_view(group) else {
            return;
        };
        let Some(c) = self.canvas_mut(group) else {
            return;
        };
        c.show_rect(lo, hi);
        let [_, y0, _, y1] = c.view_nm();
        let foot = y1 - ((y1 - y0) as f64 * crate::canvas::AUTO_PAN_INSET) as i64;
        if hi.1 > foot {
            let up = (c.centre().1 - (lo.1 / 2 + hi.1 / 2)) as f64 * c.points_per_nm();
            c.pan_points(0.0, up);
        }
    }

    /// The sheet rectangle the page view of canvas `group` keeps in view while the Drive card is open (rule 15): its
    /// ghost ([`Self::drive_marks`]) and the symbol of the valve or the valve terminal it stands on; the symbol alone
    /// where the column is refused.
    pub(crate) fn drive_view(&self, group: usize) -> Option<((i64, i64), (i64, i64))> {
        let marks = self.drive_marks(group);
        let on = match &self.property_grid.card()?.origin {
            CardOrigin::Fluid(FluidCardOrigin::Drive(d)) => match DriveAt::of(&d.cmd)? {
                DriveAt::Valve(v) => v,
                DriveAt::Position { terminal, .. } => terminal,
            },
            _ => return None,
        };
        let page = self.canvas_of(group)?.page();
        let bodies = page
            .tables
            .reps
            .iter()
            .filter(|r| r.device == Some(on))
            .flat_map(|r| {
                let [x0, y0, x1, y1] = r.body;
                [(x0, y0), (x1, y1)].map(|p| page.snapper.page_to_sheet(p))
            });
        let all: Vec<(i64, i64)> = marks
            .lines
            .into_iter()
            .chain([marks.frame])
            .flatten()
            .chain(bodies)
            .collect();
        let lo = all.iter().copied().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))?;
        let hi = all.iter().copied().reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
        Some((lo, hi))
    }

    /// The Drive card's ghost on canvas `group` (rule 15) while the card is current and its column stands on the page
    /// shown: the symbols and tubes, the frame without an actuator with the chip "Choose the actuator", what it would
    /// cross, its parts outside the drawing area and the actuator's chip.
    pub fn drive_marks(&self, group: usize) -> DriveMarks {
        let ghost = self
            .property_grid
            .card()
            .filter(|c| self.revision() == Some(c.preview.base_rev))
            .and_then(|c| match &c.origin {
                CardOrigin::Fluid(FluidCardOrigin::Drive(d)) => d.ghost.as_ref(),
                _ => None,
            });
        let (Some(ghost), Some(canvas)) = (ghost, self.canvas_of(group)) else {
            return DriveMarks::default();
        };
        let page = canvas.page();
        if page.tables.page != ghost.page {
            return DriveMarks::default();
        }
        let snapper = &page.snapper;
        let sheet = |p: (i64, i64)| snapper.page_to_sheet(p);
        let corners = |r: &ew_units::Rect| {
            (
                sheet((r.min().x.0, r.min().y.0)),
                sheet((r.max().x.0, r.max().y.0)),
            )
        };
        let ring = |r: &ew_units::Rect| {
            let ((x0, y0), (x1, y1)) = corners(r);
            vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
        };
        let mut lines: Vec<Vec<(i64, i64)>> = ghost
            .symbols
            .iter()
            .flat_map(|s| crate::tools::paths_on_sheet(&s.outline, (s.orient, s.at), snapper))
            .collect();
        lines.extend(ghost.tubes.iter().map(|t| t.iter().map(|p| sheet(*p)).collect()));
        let frame = ghost.frame.as_ref().map(ring).unwrap_or_default();
        let chip = match (&ghost.chip, &ghost.frame) {
            (Some((at, words)), _) => Some((sheet(*at), words.clone())),
            (None, Some(r)) => Some((corners(r).0, strings::text(key!("drive-chip-choose")).to_owned())),
            (None, None) => None,
        };
        DriveMarks {
            lines,
            frame,
            crossed: ghost.crossed.iter().map(ring).collect(),
            outside: ghost.outside.iter().map(corners).collect(),
            chip,
        }
    }

    /// The Details of the column `made` (rule 13): "Adds -203M1 (EW-GEN-CYL-1), -203R1 and -203R2 (EW-GEN-FCV-1),
    /// -203B1 (retracted) and -203B2 (extended) (EW-GEN-CYS-1) and 4 tubes (Default · 6/4 mm PU)", then
    /// what does not fit where one stands in a port ("The G1/8 thread of OWN-FCV-7 does not fit …"), then where they
    /// stand ("-203M1, -203R1 and -203R2 stand in +FLD"), then what becomes of its valve ("-203K1-Q3 becomes used; its
    /// function text Spare goes"), each worded where the pane draws it.
    fn drive_details(&self, made: &DriveMade) -> Vec<ew_api::Text> {
        let list = |items: Vec<ew_api::TextArg>| {
            ew_api::TextArg::List(ew_l10n::List::new(
                items,
                key!("list-joined-comma").into(),
                key!("list-joined-and").into(),
            ))
        };
        let mut adds: Vec<ew_api::TextArg> = (made.parts.iter())
            .map(|part| {
                let devices = (part.devices.iter())
                    .map(|(tag, at)| match at {
                        Some(at) => {
                            strings::keyed(key!("drive-details-with"), vec![tag.into(), at.clone().into()])
                                .into()
                        }
                        None => tag.into(),
                    })
                    .collect();
                let devices = list(devices);
                let Some(number) = &part.number else {
                    return devices;
                };
                let Some(m) = &part.mounted else {
                    return strings::keyed(key!("drive-details-with"), vec![devices, number.into()]).into();
                };
                let words = vec![devices, number.into(), m.on.clone().into()];
                let key = match m.pushed {
                    false => crate::count_key!("drive-details-screwed"),
                    true => crate::count_key!("drive-details-pushed"),
                };
                strings::counted(key, part.devices.len(), words).into()
            })
            .collect();
        let offers = self.tube_offers();
        for (tube, n) in &made.tubes {
            let words: ew_api::TextArg = match tube {
                None => self
                    .default_words()
                    .unwrap_or_else(|| key!("tube-no-size").into())
                    .into(),
                Some((copy, number)) => (offers.iter().find(|o| o.part == *copy))
                    .map_or_else(|| number.clone(), |o| self.offer_words(o))
                    .into(),
            };
            adds.push(strings::counted(crate::count_key!("drive-details-tubes"), *n, vec![words]).into());
        }
        let mut details = vec![strings::keyed(key!("drive-details-adds"), vec![list(adds)])];
        details.extend(made.misfits.iter().cloned());
        // Where the pieces stand and what the valve loses, on one line: the card shows whole at 1920 × 1080.
        let stands = made.stands.as_ref().map(|(tags, location)| {
            let n = tags.len();
            let tags = list(tags.iter().map(Into::into).collect());
            strings::counted(
                crate::count_key!("drive-details-stand"),
                n,
                vec![tags, location.into()],
            )
        });
        let loses = made
            .valve
            .as_ref()
            .map(|(tag, used, text)| match (used, text.is_empty()) {
                (true, true) => strings::keyed(key!("drive-details-used"), vec![tag.into()]),
                (true, false) => {
                    strings::keyed(key!("drive-details-used-text"), vec![tag.into(), text.into()])
                }
                (false, _) => strings::keyed(key!("drive-details-text"), vec![tag.into(), text.into()]),
            });
        details.extend(match (stands, loses) {
            (Some(a), Some(b)) => Some(strings::keyed(
                key!("drive-details-and-then"),
                vec![a.into(), b.into()],
            )),
            (a, b) => a.or(b),
        });
        details
    }
}

/// Where Next position goes from `at` (rules 16 and 17): with several selected the next of them; on a terminal the next
/// position after it in position order, wrapping, that can drive; else why it is greyed.
fn drive_next(drive: &DriveCard, at: DriveAt) -> Result<DriveAt, ew_api::Text> {
    if let Some(next) = drive.queue.get(drive.step + 1) {
        return Ok(*next);
    }
    let DriveAt::Position { terminal, .. } = at else {
        return Err(strings::keyed(key!("drive-next-terminal"), Vec::new()));
    };
    let here = drive
        .positions
        .iter()
        .position(|p| Some(p) == drive.position())
        .unwrap_or(0);
    let n = drive.positions.len();
    (1..n)
        .map(|i| &drive.positions[(here + i) % n])
        .find(|p| p.reason.is_none())
        .map(|p| DriveAt::Position {
            terminal,
            module: p.module,
            position: p.position,
        })
        .ok_or_else(|| {
            let tag = drive
                .terminal
                .as_ref()
                .map(|(_, t)| t.clone())
                .unwrap_or_default();
            strings::keyed(key!("drive-next-none"), vec![tag.into()])
        })
}

#[cfg(test)]
mod tests {
    use super::count_on;

    /// The Function counts on at its end, its digits' width kept; a text without a number at its end stays.
    #[test]
    fn the_function_counts_on() {
        for (now, next) in [
            ("Clamp 1", "Clamp 2"),
            ("Clamp 09", "Clamp 10"),
            ("Clamp 9", "Clamp 10"),
            ("Clamp", "Clamp"),
            ("", ""),
            ("Lift 2a", "Lift 2a"),
        ] {
            assert_eq!(count_on(now), next, "{now}");
        }
    }
}
