// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Supply comes in here… (`ip.supply_in`, doc 08 §14.2): the terminals or the interruption points selected are where the
//! supply enters the drawing set. The form ([`super::supply_form`]) says what comes in, per conductor its name, type and
//! voltage, and where it comes from (the project supply's origin, else a location named after the supply; the device
//! there, else the feeder's strip), a place or device left empty being not known: signals from another cabinet by their
//! address alone. On terminals it places a mark at each; on points it marks them, or changes the marks that stand. A
//! marked point prints what an external point prints and pairs with nothing. Remove the supply mark, beside it in the
//! menu, takes the marks off.
//!
//! `supply.unfed` opens the same form on the terminals a missing supply would come in at (doc 08 §14.5 rule 3).

use ew_api::commands::MarkSupplyIn;
use ew_api::output::{Id, TableRep, Uuid};
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};

use super::State;
use super::supply_form::SupplyEnd;
use crate::actions::ActionItem;
use crate::key;
use crate::shell::supply_rows::SUPPLY_IN;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, FormDialog, Mode, Outcome, failed, flag, string_param};
use crate::strings;
use crate::tools::{EntityKind, SelectionChange, selection_kinds};

impl Area<State> {
    /// The selected symbols where they are all terminals of a strip or all interruption points; `None` for anything else
    /// or nothing. A terminal selected by its record, as in Terminal strips, counts by its symbol on the page shown.
    pub(super) fn selected_supply_reps(&self) -> Option<Vec<TableRep>> {
        let t = &self.canvas()?.page().tables;
        let kinds = selection_kinds(&self.tools.selection, t);
        if kinds.is_empty() {
            let terminals = self
                .selected_terminals()
                .filter(|n| n.len() == self.tools.selection.items.len())?;
            let drawn = |f: Uuid| {
                t.reps
                    .iter()
                    .find(|r| r.terminal && r.functions.first() == Some(&f))
            };
            return terminals.iter().map(|(f, _)| drawn(*f).cloned()).collect();
        }
        let mut reps = Vec::new();
        for (e, kind) in kinds {
            if kind != EntityKind::Rep {
                return None;
            }
            reps.push(t.reps.iter().find(|r| r.id == e.0)?.clone());
        }
        let all = |of: fn(&TableRep) -> bool| reps.iter().all(of);
        (!reps.is_empty() && (all(|r| r.ip.is_some()) || all(|r| r.terminal))).then_some(reps)
    }

    /// Whether such symbols are selected.
    pub(crate) fn supply_places_selected(&self) -> bool {
        self.selected_supply_reps().is_some()
    }

    /// The selected interruption points of the page shown (their functions) and whether every one has the supply
    /// mark already; `None` when the selection holds anything else or nothing.
    pub(super) fn selected_supply_points(&self) -> Option<(Vec<Uuid>, bool)> {
        let reps = self.selected_supply_reps()?;
        let mut marked = true;
        let mut points = Vec::new();
        for rep in &reps {
            marked &= rep.ip.as_ref()?.external;
            points.push(*rep.functions.first()?);
        }
        Some((points, marked))
    }

    /// Supply comes in here… for the selected terminals or interruption points (their right-click menu); `None` for any other selection.
    pub fn supply_in_item(&self) -> Option<ActionItem> {
        self.selected_supply_reps()?;
        self.menu_item(SUPPLY_IN)
    }

    /// [`Self::supply_in_item`] in the head of Properties, for interruption points: a terminal's Properties are about
    /// the terminal, and its wire has the link where no supply reaches it.
    pub fn supply_in_link(&self) -> Option<ActionItem> {
        self.selected_supply_points()?;
        self.supply_in_item()
    }

    /// Remove the supply mark, for selected interruption points that all have it (the right-click menu's entry after
    /// [`Self::supply_in_item`]); `None` otherwise.
    pub(in crate::shell) fn supply_remove_item(&self) -> Option<ActionItem> {
        let (_, marked) = self.selected_supply_points()?;
        let mut item = self.menu_item(SUPPLY_IN).filter(|_| marked)?;
        item.label = strings::text(key!("supply-in-remove")).to_owned();
        item.params = json!({ "remove": true });
        Some(item)
    }

    /// For selected supply points that all have the mark: Take out of its group where one of them stands in
    /// a group, else, for two or more, Group these supply points; `None` otherwise (the right-click menu's entry after
    /// [`Self::supply_remove_item`]).
    pub(in crate::shell) fn supply_group_item(&self) -> Option<ActionItem> {
        let (points, marked) = self.selected_supply_points()?;
        let session = self.project_session().filter(|_| marked)?;
        let grouped = points.iter().any(|p| !session.supply_group(*p).is_empty());
        let mut item = self.menu_item(SUPPLY_IN)?;
        let (label, join) = match (grouped, points.len()) {
            (true, _) => (key!("supply-group-leave"), false),
            (false, n) if n > 1 => (key!("supply-group-join"), true),
            _ => return None,
        };
        item.label = strings::text(label).to_owned();
        item.params = json!({ "group": join });
        Some(item)
    }

    /// The form's proposals: where the marks `marks` come from when that is one place, to change it; else where the
    /// project supply's origin is, when it names one, else a location named after the supply; and the device there, the
    /// origin's, else the feeder's terminal strip.
    pub(super) fn supply_in_proposal(&self, marks: &[Uuid]) -> (String, String) {
        let proposal = || {
            (
                strings::text(key!("supply-in-location-proposal")).to_owned(),
                "-X0".to_owned(),
            )
        };
        let Some(project) = &self.project else {
            return proposal();
        };
        if let Some(now) = project.session.supply_source(marks) {
            return now;
        }
        let q = project.session.query();
        let origin = q
            .project()
            .supply
            .as_ref()
            .and_then(|s| s.origin.as_ref())
            .and_then(|o| o.source)
            .and_then(|x| q.external_refs().get(x).cloned());
        match origin {
            Some(x) => {
                let location = x
                    .location
                    .and_then(|l| q.structure_nodes().get(l))
                    .map(|n| n.code.as_str().to_owned())
                    .unwrap_or_default();
                (
                    location,
                    x.device
                        .as_ref()
                        .map(|d| d.as_str().to_owned())
                        .unwrap_or_default(),
                )
            }
            None => proposal(),
        }
    }

    /// `ip.supply_in {system?, names?, voltage?, conductors?, location?, device?, remove?, group?}` (see the module
    /// documentation). In the window without a field its form opens; otherwise a field not given takes what the form
    /// would show. A selection of anything but terminals or interruption points is refused in words.
    pub(crate) fn act_supply_in(&mut self, p: &Map<String, Value>) -> Outcome {
        let points = self.selected_supply_points().map(|(p, _)| p).unwrap_or_default();
        let (remove, group) = (flag(p, "remove"), p.get("group").and_then(Value::as_bool));
        if remove || group.is_some() {
            if points.is_empty() {
                return Outcome::refused(key!("reason-supply-in-points"));
            }
            return self.commit_from_host(&MarkSupplyIn {
                points: points.iter().copied().map(Id::from_uuid).collect(),
                location: None,
                device: None,
                remove,
                group,
            });
        }
        let ends = match self.supply_ends() {
            Ok(ends) => ends,
            Err(reason) => return Outcome::Refused { reason },
        };
        let form = match self.supply_form_given(SUPPLY_IN, &ends, p) {
            Ok(Some(form)) => form,
            Ok(None) => return Outcome::Done,
            Err(out) => return out,
        };
        let out = self.take_supply_ends(&form, &ends, &points);
        self.form_done(SUPPLY_IN, out)
    }

    /// The form of `action` as it is answered: the open one, or one with what `p` gives; `None` where it opens now.
    pub(super) fn supply_form_given(
        &mut self,
        action: &'static str,
        ends: &[SupplyEnd],
        p: &Map<String, Value>,
    ) -> Result<Option<FormDialog>, Outcome> {
        if let Some(Dialog::Form(open)) = &self.dialog
            && open.action == action
        {
            return Ok(Some(open.clone()));
        }
        let mut form = self.supply_form(action, ends);
        if p.is_empty() && self.mode == Mode::Gui {
            let _ = self.open_dialog(Dialog::Form(form));
            return Ok(None);
        }
        self.give_supply_form(&mut form, p)?;
        Ok(Some(form))
    }

    /// `supply.unfed {potential?}` (Supply… of the notice, the finding's fix, the link under a wire's size and on Fed
    /// from): selects the terminals the missing supply would come in at, on their page, and opens the form on them; with
    /// no such terminal the marks float.
    pub(crate) fn act_supply_unfed(&mut self, p: &Map<String, Value>) -> Outcome {
        let potential = match string_param(p, "potential").map(|t| t.map(str::parse::<Uuid>)) {
            Ok(None) => None,
            Ok(Some(Ok(id))) => Some(id),
            Ok(Some(Err(_))) => return failed(key!("error-bad-param"), &["potential"]),
            Err(out) => return out,
        };
        let Some((page, terminals)) = self.project_session().and_then(|s| s.unfed_terminals(potential))
        else {
            return run_handler!(self, "supply.place", &Map::new());
        };
        let _ = run_handler!(self, "tool.select", &Map::new());
        let folio = (self.page_rows().iter())
            .find(|r| r.id == page)
            .map(|r| r.folio.clone());
        if self.canvas().is_none_or(|c| c.page().tables.page != page)
            && let Some(folio) = folio
        {
            let out = run_handler!(
                self,
                "page.goto",
                &Map::from_iter([("folio".to_owned(), Value::from(folio))])
            );
            if out != Outcome::Done {
                return out;
            }
            self.sync_views();
        }
        let symbols = self.canvas().map(|c| {
            let t = &c.page().tables;
            let of = |f: &Uuid| t.reps.iter().find(|r| r.functions.first() == Some(f));
            terminals.iter().filter_map(of).map(|r| EntityRef(r.id)).collect()
        });
        let change = SelectionChange::Replace(symbols.unwrap_or_default());
        if self.tools.selection.apply(&change) {
            self.announce_selection();
        }
        run_handler!(self, "ip.supply_in", &Map::new())
    }
}
