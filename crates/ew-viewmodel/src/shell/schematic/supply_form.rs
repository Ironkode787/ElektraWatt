// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What comes in here (doc 08 §14.2): the one form of `supply.place` (Supply…, its marks float on the pointer) and
//! `ip.supply_in` (Supply comes in here… on terminals or interruption points). It asks what comes in, the voltage and,
//! per conductor, the name, the conductor and the voltage, filled before the person types; then where it comes from.
//! Place makes the marks, their origin, their group and their potentials in one undo step.
//!
//! What the form fills by itself is `shell/supply_rows.rs`. It holds what is typed: its rows are read from the open form, never from what the window sends with Enter. A
//! script gives the rows as `conductors: [{name, conductor?, voltage?}, …]`, in the form's order.

use ew_api::AnyCommand;
use ew_api::DynCommand;
use ew_api::commands::{DrawToIp, KindName, MarkSupplyIn, PlaceIp, SetFields};
use ew_api::output::{Id, InputError, SupplyPoint, TableCp, TableEnd, Uuid, conductor_of_name};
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

/// A terminal or an interruption point the form opened on; two of them on one potential are one.
#[derive(Clone, Debug)]
pub(super) struct SupplyEnd {
    /// Where it stands, in words (`-X1:L1`; a point by its name).
    label: String,
    /// What it is on ([`TableCp::node`]).
    node: Uuid,
    /// The potential there.
    point: SupplyPoint,
    /// The free side a mark is joined to; none where the potential has a mark already.
    pin: Option<TableCp>,
}

/// The potential of one conductor: what is typed, read as the potential's own values are.
struct Reading {
    name: String,
    values: Vec<(String, Value)>,
    /// Whether anything but the name is said.
    says: bool,
}

/// A mark to be placed.
pub(super) struct NewMark {
    /// Its name.
    pub name: String,
    /// Where, and what it joins.
    pub place: MarkPlace,
}

impl Area<State> {
    /// The terminals or the interruption points selected, in the order of the drawing, one per potential.
    ///
    /// # Errors
    ///
    /// Another selection, or a terminal with a wire on both sides, in words.
    pub(super) fn supply_ends(&self) -> Result<Vec<SupplyEnd>, ew_api::Text> {
        let select = || ew_api::Text::from(key!("reason-supply-in-select"));
        let session = self.project_session().ok_or_else(select)?;
        let reps = self.selected_supply_reps().ok_or_else(select)?;
        let tables = std::sync::Arc::clone(&self.canvas().ok_or_else(select)?.page().tables);
        let mut ends: Vec<((i64, i64), SupplyEnd)> = Vec::new();
        for rep in &reps {
            if let Some(ip) = &rep.ip {
                let function = *rep.functions.first().ok_or_else(select)?;
                let point = session.supply_point(function, 0).ok_or_else(select)?;
                ends.push((
                    rep.pos,
                    SupplyEnd {
                        label: ip.name.clone(),
                        node: point.potential,
                        point: SupplyPoint {
                            mark: point.mark.or(Some(function)),
                            ..point
                        },
                        pin: None,
                    },
                ));
                continue;
            }
            // Each level the symbol draws is an end of its own: a block's other level is another symbol's.
            let levels = tables.levels(rep);
            if levels.is_empty() || levels.iter().any(|l| l.reached().fluid) {
                return Err(select());
            }
            for level in levels {
                let (free, reached) = (level.free(), level.reached());
                let point = session
                    .supply_point(reached.function, reached.idx)
                    .ok_or_else(select)?;
                let shown = free.unwrap_or(reached);
                // The terminal's own tag, without the clamp ("-X1:L1/a").
                let label = shown.label.split('/').next().unwrap_or_default().to_owned();
                let pin = free.filter(|_| point.mark.is_none()).cloned();
                if pin.is_none() && point.mark.is_none() {
                    return Err(strings::keyed(
                        key!("reason-supply-both-sides"),
                        vec![label.into()],
                    ));
                }
                ends.push((
                    shown.at,
                    SupplyEnd {
                        label,
                        node: reached.node,
                        point,
                        pin,
                    },
                ));
            }
        }
        let spread = |of: fn((i64, i64)) -> i64| {
            let all = || ends.iter().map(|(at, _)| of(*at));
            all().max().unwrap_or(0) - all().min().unwrap_or(0)
        };
        if spread(|p| p.0) >= spread(|p| p.1) {
            ends.sort_by_key(|(at, _)| (at.0, at.1));
        } else {
            ends.sort_by_key(|(at, _)| (at.1, at.0));
        }
        let mut seen = std::collections::BTreeSet::new();
        Ok(ends
            .into_iter()
            .map(|(_, end)| end)
            .filter(|end| seen.insert(end.node))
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
        // A terminal is named by its designation where that is a conductor's word, else by the name given there.
        let names: Vec<String> = ends
            .iter()
            .map(|end| {
                let designation = end.label.rsplit(':').next().unwrap_or_default();
                let told = end.pin.is_some() && conductor_of_name(designation).is_some();
                match &end.point.name {
                    Some(name) if end.point.defined || !told => name.clone(),
                    _ if told => designation.to_owned(),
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
        let volts_now = system_voltage(system, project.as_ref());
        let volts_now = (ends.iter().map(|end| &end.point.voltage))
            .find(|v| !v.is_empty() && is_dc(v) == is_dc(&volts_now))
            .cloned()
            .unwrap_or(volts_now);
        let marks: Vec<Uuid> = ends.iter().filter_map(|end| end.point.mark).collect();
        let (place, device) = self.supply_in_proposal(&marks);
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
                .map(|(end, name)| {
                    let (kind, voltage) = (end.point.kind.clone(), end.point.voltage.clone());
                    if kind.is_empty() && voltage.is_empty() {
                        Conductor::named(name, &volts_now)
                    } else {
                        Conductor {
                            name: name.clone(),
                            kind,
                            voltage,
                        }
                    }
                })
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
        let placed = ends.is_empty() || ends.iter().any(|end| end.pin.is_some());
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
        remember(&mut form, ends.len());
        own_names_field(&mut form);
        if ends.is_empty() {
            let names: Vec<String> = system_names(system).iter().map(|n| (*n).to_owned()).collect();
            name_rows(&mut form, &names);
        }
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
        let places = table.supply.places;
        remember(form, places);
        Ok(())
    }

    /// The form's conductors as the potentials' values; the first that does not read is refused by its row.
    fn read_supply_form(&self, form: &FormDialog) -> Result<Vec<Reading>, ew_api::Text> {
        let session = self
            .project_session()
            .ok_or_else(|| ew_api::Text::from(key!("reason-no-project")))?;
        let rows = conductors(form);
        if rows.is_empty() {
            return Err(key!("supply-no-names").into());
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
                says: values.iter().skip(1).any(|(_, v)| !v.is_null()),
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
    /// in one undo step.
    pub(super) fn take_supply_ends(
        &mut self,
        form: &FormDialog,
        ends: &[SupplyEnd],
        points: &[Uuid],
    ) -> Outcome {
        let readings = match self.read_supply_form(form) {
            Ok(r) => r,
            Err(why) => return refused_in_words(&why),
        };
        let (shape, target, copies) = match self.ip_forms() {
            Ok(f) => f,
            Err(out) => return out,
        };
        let shape = target.unwrap_or(shape);
        let new: Vec<(usize, &TableCp)> = ends
            .iter()
            .enumerate()
            .filter_map(|(i, end)| Some((i, end.pin.as_ref()?)))
            .collect();
        let pins: Vec<TableCp> = new.iter().map(|(_, pin)| (*pin).clone()).collect();
        let names: Vec<String> = new.iter().map(|(i, _)| readings[*i].name.clone()).collect();
        let placed =
            self.with_tool(|_, cx| crate::tools::supply_place::marks_at_pins(&pins, &names, &shape, cx.page));
        let places = match placed {
            Some(Ok(places)) => places,
            Some(Err(why)) => return Outcome::Failed { message: why },
            None => return Outcome::refused(key!("reason-no-page")),
        };
        let marks: Vec<NewMark> = names
            .into_iter()
            .zip(places)
            .map(|(name, place)| NewMark { name, place })
            .collect();
        // The mark of each conductor: the one there, else the one about to be placed (in order).
        let there: Vec<Option<Uuid>> = ends
            .iter()
            .map(|end| end.point.mark.filter(|_| end.pin.is_none()))
            .collect();
        self.place_supply(
            form,
            readings,
            &there,
            points,
            &marks,
            &shape.copy.to_string(),
            copies,
        )
    }

    /// The marks `marks` placed, named `readings` in order with those that stand (`there`, one per conductor, `None`
    /// where one of `marks` is it), all of them and `points` marked with the form's origin, and every potential given
    /// what its row says; one undo step, or nothing. A reading more than `there` has no terminal: its name is said.
    #[allow(clippy::too_many_arguments)]
    fn place_supply(
        &mut self,
        form: &FormDialog,
        readings: Vec<Reading>,
        there: &[Option<Uuid>],
        points: &[Uuid],
        marks: &[NewMark],
        symbol: &str,
        copies: Vec<Value>,
    ) -> Outcome {
        if let Some(message) = self.supply_refused(marks) {
            return Outcome::Failed { message };
        }
        let mut begun = false;
        let page = self.canvas().map(|c| std::sync::Arc::clone(&c.page().tables));
        let before = self.history_cursor();
        let left: Vec<String> = readings
            .iter()
            .skip(there.len())
            .map(|r| r.name.clone())
            .collect();
        match self.supply_steps(&mut begun, form, readings, there, points, marks, symbol, copies) {
            Ok(()) => {
                // What follows a commit is said and done for the whole act: a new terminal turns to its mark's wire as
                // it does to a drawn one.
                self.tools.before_commit = page;
                self.name_step(
                    before,
                    Some(if marks.is_empty() {
                        key!("step-supply-change")
                    } else {
                        key!("step-supply-place")
                    }),
                );
                if !left.is_empty() {
                    let names = strings::and_list(&left);
                    self.notify(
                        strings::format_counted(
                            crate::count_key!("toast-supply-left"),
                            left.len(),
                            &[&names],
                        ),
                        true,
                    );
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

    /// Why the Supply tool's click where its marks stand now is refused ([`Self::supply_refused`]), with their ghost, which
    /// stays; `None` for another tool or where they can stand.
    pub(super) fn supply_click_refused(&mut self) -> Option<(String, crate::tools::Overlay)> {
        let (marks, overlay) = self
            .with_tool(|t, cx| {
                let tool = t.as_any_mut()?;
                tool.downcast_mut::<crate::tools::supply_place::SupplyTool>()?
                    .standing(cx)
            })
            .flatten()?;
        let marks: Vec<NewMark> = marks
            .into_iter()
            .map(|(name, place)| NewMark { name, place })
            .collect();
        Some((self.supply_refused(&marks)?, overlay))
    }

    /// Why the marks `marks` cannot stand where they would, in words: two of them on one potential, or one on a potential
    /// where a supply mark stands already (doc 08 §14.2 rule 7, §14.3 rule 6). One potential is one conductor.
    fn supply_refused(&self, marks: &[NewMark]) -> Option<String> {
        let joins = marks
            .iter()
            .filter_map(|m| Some((m.name.as_str(), &m.place.join.as_ref()?.0)));
        let joins: Vec<(&str, &TableCp)> = joins.collect();
        one_potential_words(&joins).or_else(|| {
            let session = self.project_session()?;
            joins.iter().find_map(|(name, pin)| {
                let there = session.supply_point(pin.function, pin.idx)?;
                there.mark?;
                let stands = there.name?;
                Some(strings::format(
                    key!("notice-supply-other-mark"),
                    &[name, &stands, &crate::describe::pin_in_sentence(&pin.label)],
                ))
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn supply_steps(
        &mut self,
        begun: &mut bool,
        form: &FormDialog,
        readings: Vec<Reading>,
        there: &[Option<Uuid>],
        points: &[Uuid],
        marks: &[NewMark],
        symbol: &str,
        mut copies: Vec<Value>,
    ) -> Result<(), Outcome> {
        let mut placed: Vec<Uuid> = Vec::new();
        for mark in marks {
            let command = self.mark_command(mark, symbol, std::mem::take(&mut copies));
            self.supply_step(begun, &command)?;
            self.sync_views();
            let point = self.canvas().and_then(|c| {
                c.page()
                    .tables
                    .reps
                    .iter()
                    .find(|r| r.pos == mark.place.pos && r.ip.as_ref().is_some_and(|ip| ip.name == mark.name))
                    .and_then(|r| r.functions.first().copied())
            });
            placed.push(point.ok_or_else(|| Outcome::refused(key!("reason-no-page")))?);
        }
        let mut new = placed.iter().copied();
        let of_row: Vec<Uuid> = there.iter().filter_map(|t| t.or_else(|| new.next())).collect();
        for ((point, there), reading) in of_row.iter().zip(there).zip(&readings) {
            let named = self
                .project_session()
                .and_then(|s| s.supply_point(*point, 0))
                .and_then(|p| p.name);
            if there.is_some() && named.as_deref() != Some(reading.name.as_str()) {
                self.supply_step(
                    begun,
                    &SetFields {
                        kind: KindName::Function,
                        targets: vec![Id::from_uuid(*point)],
                        path: "kind.ip.name".to_owned(),
                        value: Value::String(reading.name.clone()),
                        copies: Vec::new(),
                    },
                )?;
            }
        }
        let mut all = points.to_vec();
        all.extend(of_row.iter().filter(|p| !points.contains(p)));
        let known = |name: &str| match field(form, name).trim() {
            "" => Value::Null,
            text => Value::from(text),
        };
        self.supply_step(
            begun,
            // The place and the device are typed: the engine reads and refuses them.
            &AnyCommand::named::<MarkSupplyIn>(json!({
                "points": all.iter().map(Uuid::to_string).collect::<Vec<_>>(),
                "location": known("location"),
                "device": known("device"),
            })),
        )?;
        for (point, reading) in of_row.iter().zip(readings) {
            let Some(session) = self.project_session() else {
                return Err(Outcome::refused(key!("reason-no-project")));
            };
            let defined = session.supply_point(*point, 0).is_some_and(|p| p.defined);
            if !defined && !reading.says {
                continue;
            }
            let end = TableEnd::Cp {
                function: *point,
                idx: 0,
            };
            let Some(potential) = session.potential_at_end(end) else {
                continue;
            };
            let command = session
                .potential_command(potential, &reading.values)
                .map_err(|why| refused_in_words(&why))?;
            self.supply_step(begun, &command)?;
        }
        Ok(())
    }

    /// The command that places `mark`: joined to its pin by its route, else free.
    fn mark_command(&self, mark: &NewMark, symbol: &str, copies: Vec<Value>) -> AnyCommand {
        let page = self
            .canvas()
            .map(|c| c.page().tables.page.to_string())
            .unwrap_or_default();
        let ip = json!({
            "symbol": symbol,
            "pos": [mark.place.pos.0, mark.place.pos.1],
            "orient": "r0",
            "name": mark.name,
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
        let marks: Vec<NewMark> = readings
            .iter()
            .zip(places)
            .map(|(r, place)| NewMark {
                name: r.name.clone(),
                place,
            })
            .collect();
        let there = vec![None; marks.len()];
        self.place_supply(form, readings, &there, &[], &marks, symbol, copies)
    }
}

fn refused_in_words(why: &ew_api::Text) -> Outcome {
    Outcome::Failed {
        message: crate::shell::tools::rejected_words(why),
    }
}
