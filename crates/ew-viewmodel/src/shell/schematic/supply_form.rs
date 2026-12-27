// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incoming supply (doc 08 §14.2): the one form of `supply.place` (Supply…, its marks float on the pointer) and
//! `ip.supply_in` (Mark incoming supply… on terminals or interruption points). It asks what comes in, the voltage and,
//! per conductor, the name, the conductor and the voltage, filled before the person types; then where it comes from.
//! Place makes the marks, their origin, their group and their potentials in one undo step.
//!
//! What stands at a row's place is the session's to say (`Session::infeed_place`), and whether its conductor can come in
//! there too (`InfeedPlace::takes`): the form's Place and the Supply tool's click ask both, so neither places what the
//! other refuses ([`Area::supply_judged`]).
//!
//! What the form fills by itself is `shell/supply_rows.rs`. It holds what is typed: its rows are read from the open form, never from what the window sends with Enter. A
//! script gives the rows as `conductors: [{name, conductor?, voltage?}, …]`, in the form's order.

use ew_api::AnyCommand;
use ew_api::DynCommand;
use ew_api::commands::{DrawToIp, KindName, PlaceIp, SetFields};
use ew_api::output::{
    ComesIn, Conductor as Comes, Differs, Id, Infeed, InfeedPlace, InputError, TableCp, TableEnd, Uuid,
    conductor_of_name,
};
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::choices::SUPPLY_SYSTEMS;
use crate::shell::forms::FormRow;
use crate::shell::supply_rows::*;
use crate::shell::whole::Area;
use crate::shell::{FormDialog, FormField, FormTable, Outcome};
use crate::strings;
use crate::tools::supply_place::{MarkPlace, one_potential_words};

/// A terminal or an interruption point the form opened on; two of them on one potential without an infeed are one.
#[derive(Clone, Debug)]
pub(super) struct SupplyEnd {
    /// Where it stands, in words (`-X1:L1`; a point that joins nothing by its name).
    label: String,
    /// What is on it.
    place: InfeedPlace,
    /// What the row does to it.
    at: EndAt,
}

/// What stands at an end, and so what Place does there.
#[derive(Clone, Debug)]
enum EndAt {
    /// Nothing: a mark is joined to this free side.
    Free(TableCp),
    /// This infeed, which the row changes.
    Infeed(Uuid),
    /// This interruption point, which becomes the mark; with the infeed that stands at its place already, if one does.
    Point(Uuid, Option<Infeed>),
}

/// The potential of one conductor: what is typed, read as the potential's own values are.
struct Reading {
    name: String,
    values: Vec<(String, Value)>,
}

impl Reading {
    /// What it says of one member of the potential's; `None` where it says nothing of it.
    fn said(&self, member: &str) -> Option<&Value> {
        let (_, value) = self.values.iter().find(|(path, _)| path == member)?;
        Some(value).filter(|v| !v.is_null())
    }

    /// The conductor it is.
    fn conductor(&self) -> Comes {
        Comes::of_values(&self.name, &self.values)
    }
}

/// A mark to be placed.
pub(super) struct NewMark {
    /// Its conductor.
    conductor: Comes,
    /// Where, and what it joins.
    place: MarkPlace,
}

/// How one conductor of the act comes in.
#[derive(Clone, Debug)]
enum How {
    /// By the infeed that stands at this place, which its row changes with the potential (doc 08 §14.1, R11).
    Changes(Uuid, InfeedPlace),
    /// By a mark: one that is placed, or this interruption point. The potential there with how it takes the conductor;
    /// `None` for a mark that joins nothing.
    Comes(Option<Uuid>, Option<(InfeedPlace, ComesIn)>),
}

impl Area<State> {
    /// The terminals or the interruption points selected, in the order of the drawing: every infeed, and of the other
    /// places one per potential.
    ///
    /// # Errors
    ///
    /// Another selection, or a terminal with a wire on both sides, in words.
    pub(super) fn supply_ends(&self) -> Result<Vec<SupplyEnd>, ew_api::Text> {
        let select = || ew_api::Text::from(key!("reason-supply-in-select"));
        let session = self.project_session().ok_or_else(select)?;
        let reps = self.selected_supply_reps().ok_or_else(select)?;
        let tables = std::sync::Arc::clone(&self.canvas().ok_or_else(select)?.page().tables);
        let mut ends: Vec<((i64, i64), Uuid, SupplyEnd)> = Vec::new();
        for rep in &reps {
            if let Some(ip) = &rep.ip {
                let function = *rep.functions.first().ok_or_else(select)?;
                let mut place = session.infeed_place(function, 0).ok_or_else(select)?;
                let at = if ip.external {
                    EndAt::Infeed(function)
                } else {
                    EndAt::Point(function, place.here.take())
                };
                let label = place.place.clone().unwrap_or_else(|| ip.name.clone());
                ends.push((rep.pos, place.node, SupplyEnd { label, place, at }));
                continue;
            }
            // Each level the symbol draws is an end of its own: a block's other level is another symbol's.
            let levels = tables.levels(rep);
            if levels.is_empty() || levels.iter().any(|l| l.reached().fluid) {
                return Err(select());
            }
            for level in levels {
                let free = level.free();
                let clamp = free.unwrap_or_else(|| level.reached());
                let place = session
                    .infeed_place(clamp.function, clamp.idx)
                    .ok_or_else(select)?;
                let label = place.place.clone().unwrap_or_default();
                let at = match (&place.here, free) {
                    (Some(infeed), _) => EndAt::Infeed(infeed.mark),
                    (None, Some(pin)) => EndAt::Free(pin.clone()),
                    (None, None) => {
                        return Err(strings::keyed(
                            key!("reason-supply-both-sides"),
                            vec![label.into()],
                        ));
                    }
                };
                ends.push((clamp.at, place.node, SupplyEnd { label, place, at }));
            }
        }
        let spread = |of: fn((i64, i64)) -> i64| {
            let all = || ends.iter().map(|(at, ..)| of(*at));
            all().max().unwrap_or(0) - all().min().unwrap_or(0)
        };
        if spread(|p| p.0) >= spread(|p| p.1) {
            ends.sort_by_key(|(at, ..)| (at.0, at.1));
        } else {
            ends.sort_by_key(|(at, ..)| (at.1, at.0));
        }
        // An infeed is a row, once however it is selected; of the places without one a potential that comes in there, or
        // that has its row, takes no other.
        let infeeds: std::collections::BTreeSet<Uuid> = (ends.iter())
            .filter(|(.., end)| matches!(end.at, EndAt::Infeed(_)))
            .map(|(_, node, _)| *node)
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        Ok(ends
            .into_iter()
            .filter(|(_, node, end)| match end.at {
                EndAt::Infeed(mark) => seen.insert(mark),
                _ => !infeeds.contains(node) && seen.insert(*node),
            })
            .map(|(.., end)| end)
            .collect())
    }

    /// The kinds of conductor the form offers: none first, then what comes in from a supply in the order a panel builder
    /// draws it, then the rest; each as the window words it.
    fn supply_kinds(&self) -> Vec<(String, String)> {
        const FIRST: [&str; 9] = ["l1", "l2", "l3", "l", "n", "pe", "l_plus", "m", "l_minus"];
        let mut words: Vec<String> = self
            .project_session()
            .map(|s| s.field_choices("potential_def", "ptype", ""))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|c| c.value.as_str().map(str::to_owned))
            .collect();
        words.sort_by_key(|w| FIRST.iter().position(|f| f == w).unwrap_or(FIRST.len()));
        let mut out = vec![(String::new(), String::new())];
        out.extend(words.into_iter().map(|w| {
            let text = strings::choice_text(&w);
            (w, text)
        }));
        out
    }

    /// The form of `action`, filled (doc 08 §14.2 rules 3 to 7): for the marks that float with no `ends`, else for the
    /// terminals or points `ends`.
    pub(super) fn supply_form(&self, action: &'static str, ends: &[SupplyEnd]) -> FormDialog {
        let project = self.project_session().and_then(ew_api::Session::project_supply);
        // A potential is named as a person named it; a terminal nobody named by its designation where that is a conductor's
        // word, a point by its own name.
        let names: Vec<String> = ends
            .iter()
            .map(|end| {
                if let Some(name) = &end.place.given {
                    return name.clone();
                }
                let designation = end.label.rsplit(':').next().unwrap_or_default();
                match (&end.at, &end.place.here) {
                    (_, Some(infeed)) => infeed.name.clone(),
                    (EndAt::Point(..), _) => end.place.printed.clone(),
                    _ if conductor_of_name(designation).is_some() => designation.to_owned(),
                    _ => String::new(),
                }
            })
            .collect();
        let system = if ends.is_empty() {
            project.as_ref().map_or("supply_3p", |(s, _)| s)
        } else {
            system_of(&names)
        };
        // The voltage the marks and the potentials there hold, where it is of the system's current, else the system's.
        let held = |(end, name): (&SupplyEnd, &String)| {
            Conductor::held(name, end.place.kind(), end.place.volts(), "")
        };
        let held: Vec<Conductor> = ends.iter().zip(&names).map(held).collect();
        let volts_now = start_voltage(system, &held, project.as_ref());
        let volts_now = (ends.iter().map(|end| end.place.volts()))
            .find(|v| !v.is_empty() && is_dc(v) == is_dc(&volts_now))
            .unwrap_or(volts_now);
        let marks: Vec<Uuid> = (ends.iter())
            .filter_map(|end| end.place.here.as_ref().map(|infeed| infeed.mark))
            .collect();
        let [(place, places), (device, devices)] = self.supply_in_proposal(&marks);
        let kinds = self.supply_kinds();
        let column = |k| (strings::text(k).to_owned(), String::new());
        let (conductor, volts) = (
            column(key!("supply-column-conductor")),
            column(key!("supply-column-voltage")),
        );
        let table = if ends.is_empty() {
            FormTable {
                name: "conductors",
                heading_key: key!("supply-conductors"),
                fixed: true,
                key_label: key!("supply-column-name"),
                add_key: key!("supply-conductors"),
                columns: vec![conductor, volts],
                rows: Vec::new(),
                lists: vec![Vec::new(), kinds, Vec::new()],
                supply: Default::default(),
            }
        } else {
            let mut rows: Vec<Conductor> = ends
                .iter()
                .zip(&names)
                .map(|(end, name)| Conductor::held(name, end.place.kind(), end.place.volts(), &volts_now))
                .collect();
            fill_dc(&mut rows);
            FormTable {
                name: "conductors",
                heading_key: key!("supply-conductors"),
                fixed: true,
                key_label: key!("supply-column-at"),
                add_key: key!("supply-conductors"),
                columns: vec![column(key!("supply-column-name")), conductor, volts],
                rows: ends
                    .iter()
                    .zip(rows)
                    .map(|(end, c)| FormRow {
                        key: end.label.clone(),
                        cells: vec![c.name, c.kind, c.voltage],
                    })
                    .collect(),
                lists: vec![Vec::new(), Vec::new(), kinds, Vec::new()],
                supply: Default::default(),
            }
        };
        let placed = ends.is_empty() || ends.iter().any(|end| matches!(end.at, EndAt::Free(_)));
        let mut form = FormDialog {
            action,
            title_key: key!("supply-form-title"),
            ok_key: if placed {
                key!("supply-place-ok")
            } else {
                key!("dialog-apply")
            },
            fields: vec![
                FormField {
                    choices: &SUPPLY_SYSTEMS,
                    ..text_field("system", key!("supply-place-system"), system.to_owned())
                },
                text_field("voltage", key!("supply-column-voltage"), volts_now.clone()),
                text_field("location", key!("supply-in-location"), place),
                text_field("device", key!("supply-in-device"), device),
            ],
            error: None,
            table: Some(table),
        };
        // Every row states a voltage of its own: the field shows the first.
        let told = |c: &Conductor| !c.voltage.is_empty();
        if voltage_untaken(&form)
            && let Some(c) = conductors(&form).into_iter().find(told)
        {
            set_field(&mut form, "voltage", c.voltage);
        }
        remember_places(&mut form, ends.iter().map(|end| end.place.clone()).collect());
        if let Some(table) = &mut form.table {
            let of_new = if marks.len() < ends.len() {
                self.supply_in_proposal(&[]).map(|(text, _)| text)
            } else {
                Default::default()
            };
            let [at, from] = of_new;
            table.supply.origins = [("location", (places, at)), ("device", (devices, from))].into();
        }
        own_names_field(&mut form);
        if ends.is_empty() {
            let names: Vec<String> = system_names(system).iter().map(|n| (*n).to_owned()).collect();
            name_rows(&mut form, &names);
        }
        tell_lines(&mut form, self.project_session());
        form
    }

    /// Sets what a script gave in the form, as a person's typing would.
    pub(super) fn give_supply_form(
        &self,
        form: &mut FormDialog,
        p: &Map<String, Value>,
    ) -> Result<(), Outcome> {
        let project = self.project_session().and_then(ew_api::Session::project_supply);
        for name in ["system", "names", "voltage", "location", "device"] {
            let Some(value) = p.get(name) else { continue };
            // A field given empty (or null) is not known (doc 06 §3.5: an address alone, or a far end not known).
            let value = value.as_str().map(str::trim).unwrap_or_default().to_owned();
            if name == "system" && value.is_empty() {
                continue;
            }
            if name == "names" && field(form, "system") != OWN {
                continue;
            }
            if let Some(table) = &mut form.table {
                table.supply.origins.remove(name);
            }
            let another = field(form, name) != value;
            set_field(form, name, value);
            if name != "system" || another {
                follow_field(form, name, project.as_ref());
            }
        }
        let Some(rows) = p.get("conductors") else {
            return Ok(());
        };
        let bad = || crate::shell::failed(key!("error-bad-param"), &["conductors"]);
        let rows = rows.as_array().ok_or_else(bad)?;
        let text =
            |row: &Value, name: &str| row.get(name).and_then(Value::as_str).map(|t| t.trim().to_owned());
        if form.table.as_ref().is_some_and(|t| !stands_at(t)) {
            let names: Vec<String> = rows.iter().filter_map(|r| text(r, "name")).collect();
            if names.len() != rows.len() {
                return Err(bad());
            }
            name_rows(form, &names);
        }
        let Some(table) = &mut form.table else {
            return Ok(());
        };
        let at = stands_at(table);
        if at {
            rows_at_places(table, rows.len());
        } else if rows.len() > table.rows.len() {
            return Err(bad());
        }
        for (i, given) in rows.iter().enumerate() {
            let now = conductor_of(table, &table.rows[i]);
            let kind = match text(given, "conductor") {
                // The stored word or the window's (`l_plus`, `L+`).
                Some(k) => table.lists[usize::from(at) + 1]
                    .iter()
                    .find(|(value, words)| *value == k || *words == k)
                    .map(|(value, _)| value.clone())
                    .ok_or_else(bad)?,
                None => now.kind,
            };
            let c = Conductor {
                name: text(given, "name").unwrap_or(now.name),
                kind,
                voltage: text(given, "voltage").unwrap_or(now.voltage),
            };
            set_conductor(at, &mut table.rows[i], c);
        }
        remember(form);
        tell_lines(form, self.project_session());
        Ok(())
    }

    /// The form's conductors as the potentials' values; the first that does not read is refused by its row, and so is a
    /// location that names none or several, before anything is placed or floats.
    fn read_supply_form(&self, form: &FormDialog) -> Result<Vec<Reading>, ew_api::Text> {
        let session = self
            .project_session()
            .ok_or_else(|| ew_api::Text::from(key!("reason-no-project")))?;
        let rows = conductors(form);
        if rows.is_empty() {
            return Err(key!("supply-no-names").into());
        }
        let location = field(form, "location").trim();
        if !location.is_empty() {
            session.supply_location(location)?;
        }
        let mut out = Vec::new();
        for (i, c) in rows.iter().enumerate() {
            if c.name.trim().is_empty() {
                let at = form
                    .table
                    .as_ref()
                    .map(|t| t.rows[i].key.clone())
                    .unwrap_or_default();
                return Err(strings::keyed(key!("supply-unnamed"), vec![at.trim().into()]));
            }
            let refused = |why: ew_api::output::InputError| {
                let why = match why {
                    InputError::Invalid(why) => why,
                    InputError::NotOneOf { typed, options } => {
                        crate::properties::not_one_of_words("potential_def", "ptype", &typed, &options)
                    }
                    InputError::UnknownPart(typed) => {
                        strings::keyed(key!("error-bad-param"), vec![typed.into()])
                    }
                    InputError::Ambiguous { .. } => {
                        strings::keyed(key!("error-bad-param"), vec!["name".into()])
                    }
                };
                strings::keyed(
                    key!("supply-row-refused"),
                    vec![c.name.as_str().into(), why.into()],
                )
            };
            let mut values = session.potential_values("name", c.name.trim()).map_err(refused)?;
            for (path, text) in [("ptype", &c.kind), ("voltage", &c.voltage)] {
                if text.trim().is_empty() {
                    values.push((path.to_owned(), Value::Null));
                    if path == "voltage" {
                        values.push(("env.ac_dc".to_owned(), Value::Null));
                    }
                } else {
                    values.extend(session.potential_values(path, text.trim()).map_err(refused)?);
                }
            }
            out.push(Reading {
                name: c.name.trim().to_owned(),
                values,
            });
        }
        Ok(out)
    }

    /// The names of the form's conductors, each read and found right; for the marks that float.
    pub(super) fn supply_form_names(&self, form: &FormDialog) -> Result<Vec<String>, ew_api::Text> {
        Ok(self.read_supply_form(form)?.into_iter().map(|r| r.name).collect())
    }

    /// Place, on terminals or points (doc 08 §14.2 rules 7, 8 and 10): the marks that are not there yet, each at its
    /// terminal, the names of those that are, the origin and the group of `points` and all of them, and the potentials,
    /// in one undo step. `shown`: the form stood in the window, with its lines.
    pub(super) fn take_supply_ends(
        &mut self,
        form: &FormDialog,
        ends: &[SupplyEnd],
        points: &[Uuid],
        shown: bool,
    ) -> Outcome {
        let readings = match self.read_supply_form(form) {
            Ok(r) => r,
            Err(why) => return refused_in_words(&why),
        };
        let of = strings::LengthOf::project(self.project_session());
        let mut hows = Vec::new();
        for (end, reading) in ends.iter().zip(&readings) {
            let conductor = reading.conductor();
            let judged = match &end.at {
                EndAt::Infeed(mark) => Ok(How::Changes(*mark, end.place.clone())),
                EndAt::Point(_, Some(stands)) => Err(stands_words(&conductor, stands, &end.label)),
                EndAt::Point(point, None) => (comes_in(&end.place, &conductor, &end.label, of))
                    .map(|how| How::Comes(Some(*point), Some((end.place.clone(), how)))),
                EndAt::Free(_) => comes_in(&end.place, &conductor, &end.label, of)
                    .map(|how| How::Comes(None, Some((end.place.clone(), how)))),
            };
            match judged {
                Ok(how) => hows.push(how),
                Err(message) => return Outcome::Failed { message },
            }
        }
        let (shape, target, copies) = match self.ip_forms() {
            Ok(f) => f,
            Err(out) => return out,
        };
        let shape = target.unwrap_or(shape);
        let new: Vec<(TableCp, Comes)> = (ends.iter().zip(&readings))
            .filter_map(|(end, reading)| match &end.at {
                EndAt::Free(pin) => Some((pin.clone(), reading.conductor())),
                _ => None,
            })
            .collect();
        let pins: Vec<TableCp> = new.iter().map(|(pin, _)| pin.clone()).collect();
        let names: Vec<String> = new.iter().map(|(_, c)| c.name.clone()).collect();
        let placed =
            self.with_tool(|_, cx| crate::tools::supply_place::marks_at_pins(&pins, &names, &shape, cx.page));
        let places = match placed {
            Some(Ok(places)) => places,
            Some(Err(why)) => return Outcome::Failed { message: why },
            None => return Outcome::refused(key!("reason-no-page")),
        };
        let marks: Vec<NewMark> = (new.into_iter().zip(places))
            .map(|((_, conductor), place)| NewMark { conductor, place })
            .collect();
        let act = SupplyAct {
            form,
            readings,
            hows,
            points: points.to_vec(),
            marks,
            symbol: shape.copy.to_string(),
        };
        self.place_supply(act, copies, shown)
    }

    /// The act done, in one undo step or not at all, and what it leaves to say: the conductors without a terminal, and,
    /// unless the form `shown` said it, those that came in again and the names another potential bears.
    fn place_supply(&mut self, act: SupplyAct<'_>, copies: Vec<Value>, shown: bool) -> Outcome {
        let mut begun = false;
        let page = self.canvas().map(|c| std::sync::Arc::clone(&c.page().tables));
        let before = self.history_cursor();
        let mut said = self.supply_said(&act, shown);
        let looks = self.wire_looks();
        match self.supply_steps(&mut begun, &act, copies) {
            Ok(()) => {
                // What follows a commit is said and done for the whole act: a new terminal turns to its mark's wire as
                // it does to a drawn one.
                self.tools.before_commit = page;
                self.name_step(
                    before,
                    Some(if act.marks.is_empty() {
                        key!("step-supply-change")
                    } else {
                        key!("step-supply-place")
                    }),
                );
                said.extend(self.wires_changed(&looks, &[]));
                self.tools.looks_before = None;
                if !said.is_empty() {
                    self.notify(said.join(" "), true);
                }
                Outcome::Done
            }
            Err(out) => {
                // All or nothing: the steps taken before the refusal go back.
                if begun {
                    let _ = self.step_history(false);
                }
                out
            }
        }
    }

    /// What the message after the act says (doc 08 §14.7: `toast-supply-left`, S20, S25), asked before it is done.
    fn supply_said(&self, act: &SupplyAct<'_>, shown: bool) -> Vec<String> {
        let mut said = Vec::new();
        let mut say = |key: strings::CountKey, names: &[String]| {
            if !names.is_empty() {
                let list = strings::and_list(names);
                said.push(strings::format_counted(key, names.len(), &[&list]));
            }
        };
        let left = act.readings.iter().skip(act.hows.len());
        let left: Vec<String> = left.map(|r| r.name.clone()).collect();
        say(crate::count_key!("toast-supply-left"), &left);
        if shown {
            return said;
        }
        let (mut again, mut borne) = (Vec::new(), Vec::new());
        for (how, reading) in act.hows.iter().zip(&act.readings) {
            let How::Comes(_, at) = how else { continue };
            if let Some((place, ComesIn::Again)) = at
                && !place.elsewhere.is_empty()
            {
                again.push(reading.name.clone());
            }
            let session = self.project_session();
            let place = at.as_ref().map(|(place, _)| place);
            let other = session.and_then(|s| s.name_borne_at(&reading.name, place));
            borne.extend(other.map(|at| (reading.name.clone(), at)));
        }
        say(crate::count_key!("toast-supply-again"), &again);
        said.extend(borne_words(&borne));
        said
    }

    /// Why the Supply tool's click where its marks stand now is refused ([`Self::supply_judged`]), with their ghost, which
    /// stays; `None` for another tool or where they can stand.
    pub(super) fn supply_click_refused(&mut self) -> Option<(String, crate::tools::Overlay)> {
        let form = self.state().floating_supply.clone()?;
        let readings = self.read_supply_form(&form).ok()?;
        let (marks, overlay) = self
            .with_tool(|t, cx| {
                let tool = t.as_any_mut()?;
                tool.downcast_mut::<crate::tools::supply_place::SupplyTool>()?
                    .standing(cx)
            })
            .flatten()?;
        let marks: Vec<NewMark> = (readings.iter().zip(marks))
            .map(|(reading, (_, place))| NewMark {
                conductor: reading.conductor(),
                place,
            })
            .collect();
        Some((self.supply_judged(&marks).err()?, overlay))
    }

    /// How each of the marks `marks` comes in where it would stand (doc 08 §14.1, R2, R4, R6 and R7).
    ///
    /// # Errors
    ///
    /// Why they cannot stand there, in words: two of them on one potential, one where an infeed stands already, or one on
    /// a potential that is another conductor.
    fn supply_judged(&self, marks: &[NewMark]) -> Result<Vec<How>, String> {
        let session = self.project_session();
        let place = |m: &NewMark| {
            let (pin, _) = m.place.join.as_ref()?;
            session?.infeed_place(pin.function, pin.idx)
        };
        let places: Vec<Option<InfeedPlace>> = marks.iter().map(place).collect();
        let joins = (marks.iter().zip(&places)).filter_map(|(m, p)| {
            Some((
                m.conductor.name.as_str(),
                &m.place.join.as_ref()?.0,
                p.as_ref()?.node,
            ))
        });
        if let Some(why) = one_potential_words(&joins.collect::<Vec<_>>()) {
            return Err(why);
        }
        let mark = strings::LengthOf::project(self.project_session());
        let of = |(m, place): (&NewMark, Option<InfeedPlace>)| {
            let Some(place) = place else {
                return Ok(How::Comes(None, None));
            };
            let at = place.place.clone().unwrap_or_default();
            if let Some(stands) = &place.here {
                return Err(stands_words(&m.conductor, stands, &at));
            }
            let how = comes_in(&place, &m.conductor, &at, mark)?;
            Ok(How::Comes(None, Some((place, how))))
        };
        marks.iter().zip(places).map(of).collect()
    }

    fn supply_steps(
        &mut self,
        begun: &mut bool,
        act: &SupplyAct<'_>,
        mut copies: Vec<Value>,
    ) -> Result<(), Outcome> {
        // The marks to be placed, in the order of the conductors that have none, each named as its potential spells it.
        let spelled: Vec<String> = (act.hows.iter().zip(&act.readings))
            .map(|(how, reading)| match how {
                How::Comes(_, Some((place, ComesIn::Again))) => place.spelled(&reading.name),
                _ => None,
            })
            .zip(&act.readings)
            .map(|(own, reading)| own.unwrap_or(&reading.name).to_owned())
            .collect();
        let mut marks = act.marks.iter();
        let mut of_row: Vec<Uuid> = Vec::new();
        for (how, name) in act.hows.iter().zip(&spelled) {
            match how {
                How::Changes(mark, _) => of_row.push(*mark),
                How::Comes(Some(point), _) => {
                    let own = self.project_session().and_then(|s| s.infeed_place(*point, 0));
                    if own.is_none_or(|p| p.printed != *name) {
                        self.supply_step(begun, &named(&[*point], name))?;
                    }
                    of_row.push(*point);
                }
                How::Comes(None, _) => {
                    let mark = (marks.next()).ok_or_else(|| Outcome::refused(key!("reason-no-page")))?;
                    let command = self.mark_command(mark, name, &act.symbol, std::mem::take(&mut copies));
                    self.supply_step(begun, &command)?;
                    self.sync_views();
                    let point = self.canvas().and_then(|c| {
                        let reps = &c.page().tables.reps;
                        let is = |r: &&ew_api::output::TableRep| {
                            r.pos == mark.place.pos && r.ip.as_ref().is_some_and(|ip| ip.name == *name)
                        };
                        reps.iter().find(is).and_then(|r| r.functions.first().copied())
                    });
                    of_row.push(point.ok_or_else(|| Outcome::refused(key!("reason-no-page")))?);
                }
            }
        }
        // A new name of a potential goes to every mark of it that bore the old one (R11).
        for (how, reading) in act.hows.iter().zip(&act.readings) {
            let How::Changes(mark, place) = how else { continue };
            let infeeds = || place.here.iter().chain(&place.elsewhere);
            let old = match &place.given {
                Some(name) => Some(name.clone()),
                None => infeeds().find(|i| i.mark == *mark).map(|i| i.name.clone()),
            };
            if old.as_deref() == Some(reading.name.as_str()) {
                continue;
            }
            let bore = infeeds().filter(|i| i.mark == *mark || Some(&i.name) == old.as_ref());
            let bore: Vec<Uuid> = bore.map(|i| i.mark).collect();
            self.supply_step(begun, &named(&bore, &reading.name))?;
        }
        let mut all = act.points.clone();
        all.extend(of_row.iter().filter(|p| !act.points.contains(p)));
        let comes = |(point, how): (&Uuid, &How)| matches!(how, How::Comes(..)).then_some(*point);
        let new: Vec<Uuid> = of_row.iter().zip(&act.hows).filter_map(comes).collect();
        for ((location, device), points) in self.sources(act.form, &all, &new) {
            let Some(session) = self.project_session() else {
                return Err(Outcome::refused(key!("reason-no-project")));
            };
            let command = session
                .supply_in_command(&points, &location, &device)
                .map_err(|why| refused_in_words(&why))?;
            self.supply_step(begun, &command)?;
        }
        for ((point, how), reading) in of_row.iter().zip(&act.hows).zip(&act.readings) {
            let Some(session) = self.project_session() else {
                return Err(Outcome::refused(key!("reason-no-project")));
            };
            let end = TableEnd::Cp {
                function: *point,
                idx: 0,
            };
            let now = session.infeed_place(*point, 0);
            let Some((now, potential)) = now.zip(session.potential_at_end(end)) else {
                continue;
            };
            let values = to_write(how, reading, &now);
            if values.is_empty() {
                continue;
            }
            let command = session
                .potential_command(potential, &values)
                .map_err(|why| refused_in_words(&why))?;
            self.supply_step(begun, &command)?;
        }
        Ok(())
    }

    /// Where each of `points` comes from after the act, as location and device, with the points of one origin together:
    /// what the form says, but its own where the form shows a field as differing (doc 08 §14.1, R10); an infeed of `new`
    /// has none of its own and gets what the form starts with where no infeed stands. An origin whose points all have it
    /// already is left out.
    fn sources(
        &self,
        form: &FormDialog,
        points: &[Uuid],
        new: &[Uuid],
    ) -> Vec<((String, String), Vec<Uuid>)> {
        let mut out: Vec<((String, String), Vec<Uuid>)> = Vec::new();
        let now = |point: &Uuid| self.project_session()?.supply_source(*point);
        for point in points {
            let own = match now(point) {
                None if new.contains(point) => self.supply_in_proposal(&[]).map(|(text, _)| text).into(),
                own => own.unwrap_or_default(),
            };
            let of = |name: &str, own: String| match origin_varies(form, name) {
                Some(_) => own,
                None => field(form, name).trim().to_owned(),
            };
            let source = (of("location", own.0), of("device", own.1));
            match out.iter_mut().find(|(s, _)| *s == source) {
                Some((_, points)) => points.push(*point),
                None => out.push((source, vec![*point])),
            }
        }
        out.retain(|(source, points)| points.iter().any(|p| now(p).as_ref() != Some(source)));
        out
    }

    /// The command that places `mark` under the name `name`: joined to its pin by its route, else free.
    fn mark_command(&self, mark: &NewMark, name: &str, symbol: &str, copies: Vec<Value>) -> AnyCommand {
        let page = self
            .canvas()
            .map(|c| c.page().tables.page.to_string())
            .unwrap_or_default();
        let ip = json!({
            "symbol": symbol,
            "pos": [mark.place.pos.0, mark.place.pos.1],
            "orient": "r0",
            "name": name,
            "direction": "target",
        });
        let mut params = match &mark.place.join {
            Some((pin, route)) => json!({
                "a": {"cp": {"function": pin.function.to_string(), "idx": pin.idx}},
                "page": page,
                "route": route.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(),
                "ip": ip,
            }),
            None => {
                let mut params = ip;
                params["page"] = Value::from(page);
                params
            }
        };
        if !copies.is_empty() {
            params["copies"] = Value::Array(copies);
        }
        if mark.place.join.is_some() {
            AnyCommand::named::<DrawToIp>(params)
        } else {
            AnyCommand::named::<PlaceIp>(params)
        }
    }

    /// One command of the act, folded into the step `begun` before it.
    fn supply_step(&mut self, begun: &mut bool, command: &dyn DynCommand) -> Result<(), Outcome> {
        let (rev, mark) = (self.revision(), self.step_mark());
        let out = self.commit_from_host(command);
        if out != Outcome::Done {
            return Err(out);
        }
        if *begun {
            self.fold_since(&mark);
        }
        *begun |= self.revision() != rev;
        Ok(())
    }

    /// The marks that float, placed at `places` (doc 08 §14.2 rule 8).
    pub(super) fn take_floating_supply(
        &mut self,
        form: &FormDialog,
        places: Vec<MarkPlace>,
        symbol: &str,
        copies: Vec<Value>,
    ) -> Outcome {
        let readings = match self.read_supply_form(form) {
            Ok(r) => r,
            Err(why) => return refused_in_words(&why),
        };
        let marks: Vec<NewMark> = (readings.iter().zip(places))
            .map(|(r, place)| NewMark {
                conductor: r.conductor(),
                place,
            })
            .collect();
        let hows = match self.supply_judged(&marks) {
            Ok(hows) => hows,
            Err(message) => return Outcome::Failed { message },
        };
        let act = SupplyAct {
            form,
            readings,
            hows,
            points: Vec::new(),
            marks,
            symbol: symbol.to_owned(),
        };
        self.place_supply(act, copies, false)
    }
}

/// What Place does.
struct SupplyAct<'a> {
    form: &'a FormDialog,
    /// The form's conductors, in order.
    readings: Vec<Reading>,
    /// How each of them comes in; a conductor more has no terminal.
    hows: Vec<How>,
    /// The interruption points selected: they take the form's origin too.
    points: Vec<Uuid>,
    /// The marks to be placed, one per conductor that has none, in order.
    marks: Vec<NewMark>,
    /// The library copy of their symbol.
    symbol: String,
}

/// The command that names the interruption points `points`.
fn named(points: &[Uuid], name: &str) -> SetFields {
    SetFields {
        kind: KindName::Function,
        targets: points.iter().copied().map(Id::from_uuid).collect(),
        path: "kind.ip.name".to_owned(),
        value: Value::String(name.to_owned()),
        copies: Vec::new(),
    }
}

/// What the potential `now`, on which the conductor `reading` has come in, is given (doc 08 §14.1, R5 and R11): of a new
/// one all its row says; of one that comes in again only the type and the voltage it lacks; of one whose infeed the row
/// changes what the row says other than it has.
fn to_write(how: &How, reading: &Reading, now: &InfeedPlace) -> Vec<(String, Value)> {
    let name = |name: &str| ("name".to_owned(), Value::from(name));
    let member = |path: &str| {
        let value = reading.said(path).cloned().unwrap_or(Value::Null);
        (path.to_owned(), value)
    };
    let volts = || [member("voltage"), member("env.ac_dc")];
    let mut out = Vec::new();
    match how {
        How::Comes(_, Some((_, ComesIn::Again))) => {
            if now.ptype.is_none() && reading.said("ptype").is_some() {
                out.push(member("ptype"));
            }
            if now.voltage.is_none() && reading.said("voltage").is_some() {
                out.extend(volts());
            }
            // A definition made here bears the potential's own name, not the alias it came in by.
            if let (false, false, Some(given)) = (out.is_empty(), now.defined, &now.given) {
                out.push(name(given));
            }
        }
        How::Comes(..) => {
            out.push(member("ptype"));
            out.extend(volts());
            // A name alone is the mark's: it needs no definition.
            if !now.defined && out.iter().all(|(_, v)| v.is_null()) {
                return Vec::new();
            }
            out.push(name(&reading.name));
        }
        How::Changes(_, was) => {
            let typed = reading.conductor();
            if typed.ptype != was.ptype {
                out.push(member("ptype"));
            }
            if (typed.voltage, &typed.ac_dc) != (was.voltage, &was.ac_dc) {
                out.extend(volts());
            }
            if !now.defined && out.iter().all(|(_, v)| v.is_null()) {
                // What the potential has without a definition cannot be taken away here.
                return Vec::new();
            }
            if !now.defined || was.given.as_deref() != Some(reading.name.as_str()) {
                out.push(name(&reading.name));
            }
        }
    }
    out
}

/// How `conductor` comes in at `place`, which the sentence names `at`.
///
/// # Errors
///
/// That it is another conductor than the potential there, in words (doc 08 §14.7, S16 to S18).
fn comes_in(
    place: &InfeedPlace,
    conductor: &Comes,
    at: &str,
    of: strings::LengthOf,
) -> Result<ComesIn, String> {
    let there = place.there();
    let new = conductor.name.as_str();
    place.takes(conductor).map_err(|differs| match differs {
        Differs::Name => strings::format(key!("notice-supply-other-name"), &[new, at, there]),
        Differs::Type => {
            let word = strings::choice_text;
            let (kind, kind_there) = (word(&conductor.kind()), word(&place.kind()));
            strings::format(
                key!("notice-supply-other-type"),
                &[new, &kind, there, at, &kind_there],
            )
        }
        Differs::Voltage { there, volts: has } => {
            let volts = |v: String| strings::mm_number(&v, of);
            strings::format(
                key!("notice-supply-other-voltage"),
                &[new, &volts(conductor.volts()), &there, at, &volts(has)],
            )
        }
    })
}

/// That `conductor` cannot come in at the place `at`, where the infeed `stands` is (S19).
fn stands_words(conductor: &Comes, stands: &Infeed, at: &str) -> String {
    strings::format(
        key!("notice-supply-other-mark"),
        &[&conductor.name, at, &stands.name],
    )
}

fn refused_in_words(why: &ew_api::Text) -> Outcome {
    Outcome::Failed {
        message: crate::shell::tools::rejected_words(why),
    }
}
