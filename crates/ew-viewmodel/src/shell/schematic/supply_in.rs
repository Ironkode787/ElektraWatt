// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mark incoming supply… (`ip.supply_in`, doc 08 §14.2): the terminals or the interruption points selected are where the
//! supply enters the drawing set. The form ([`super::supply_form`]) says what comes in, per conductor its name, type and
//! voltage, and where it comes from (the project supply's origin, else a location named after the supply; the device
//! there, else the feeder's strip), a place or device left empty being not known: signals from another cabinet by their
//! address alone. On terminals it places a mark at each; on points it marks them, or changes the marks that stand. A
//! marked point prints what an external point prints and pairs with nothing. Remove the supply mark, beside it in the
//! menu, takes the marks off.
//!
//! `supply.unfed` opens the same form on the terminals a missing supply would come in at (doc 08 §14.5 rule 3), or on an
//! infeed that stands (§14.4 rule 7).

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
    /// or nothing. A terminal selected by its record, as in Terminal strips, counts by its symbols on the page shown: a
    /// block has one per level.
    pub(super) fn selected_supply_reps(&self) -> Option<Vec<TableRep>> {
        let t = &self.canvas()?.page().tables;
        let kinds = selection_kinds(&self.tools.selection, t);
        if kinds.is_empty() {
            let terminals = self
                .selected_terminals()
                .filter(|n| n.len() == self.tools.selection.items.len())?;
            let mut reps = Vec::new();
            for (f, _) in terminals {
                let drawn = t
                    .reps
                    .iter()
                    .filter(|r| r.terminal && r.functions.first() == Some(&f));
                let before = reps.len();
                reps.extend(drawn.cloned());
                if reps.len() == before {
                    return None;
                }
            }
            return Some(reps);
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

    /// Mark incoming supply… for the selected terminals or interruption points (their right-click menu); `None` for any other selection.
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

    /// For selected supply points that all have the mark: Remove from the group where one of them stands in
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

    /// What the form starts Comes from and Device at that location with, each with how many values it has (doc 08 §14.1, R10): of the
    /// infeeds `marks` at its rows the one they share, or nothing where they differ; without an infeed there the origin
    /// the project has for a new supply, else a location named after the supply and the feeder's terminal strip.
    pub(super) fn supply_in_proposal(&self, marks: &[Uuid]) -> [(String, usize); 2] {
        let session = self.project_session();
        let source = |mark: &Uuid| session?.supply_source(*mark);
        let mut now: Vec<(String, String)> = marks.iter().filter_map(source).collect();
        if now.is_empty() {
            now.push(
                session
                    .and_then(ew_api::Session::proposed_source)
                    .unwrap_or_else(|| {
                        let location = strings::text(key!("supply-in-location-proposal"));
                        (location.to_owned(), "-X0".to_owned())
                    }),
            );
        }
        let one = |of: fn(&(String, String)) -> &String| {
            let values: std::collections::BTreeSet<&String> = now.iter().map(of).collect();
            let shared = values.first().filter(|_| values.len() == 1);
            (shared.map(|v| (*v).clone()).unwrap_or_default(), values.len())
        };
        [one(|s| &s.0), one(|s| &s.1)]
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
                location_node: None,
                device: None,
                remove,
                group,
            });
        }
        let ends = match self.supply_ends() {
            Ok(ends) => ends,
            Err(reason) => return Outcome::Refused { reason },
        };
        let shown = matches!(&self.dialog, Some(Dialog::Form(f)) if f.action == SUPPLY_IN);
        let form = match self.supply_form_given(SUPPLY_IN, &ends, p) {
            Ok(Some(form)) => form,
            Ok(None) => return Outcome::Done,
            Err(out) => return out,
        };
        let out = self.take_supply_ends(&form, &ends, &points, shown);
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

    /// `supply.unfed {potential?, infeed?}` (Supply… of the notice, the finding's fix, the link under a wire's size and on
    /// Fed from): selects the terminals the missing supply would come in at, on their page, and opens the form on them;
    /// with no such terminal the marks float. With `infeed`, a supply mark's function, the form opens on that mark; with
    /// `potential` beside it on the infeed at the place that potential was picked at, where one stands there.
    pub(crate) fn act_supply_unfed(&mut self, p: &Map<String, Value>) -> Outcome {
        let id = |name: &str| match string_param(p, name).map(|t| t.map(str::parse::<Uuid>)) {
            Ok(None) => Ok(None),
            Ok(Some(Ok(id))) => Ok(Some(id)),
            Ok(Some(Err(_))) => Err(failed(key!("error-bad-param"), &[name])),
            Err(out) => Err(out),
        };
        let (potential, infeed) = match id("potential").and_then(|p| Ok((p, id("infeed")?))) {
            Ok(ids) => ids,
            Err(out) => return out,
        };
        let picked = self.state().picked_at.filter(|(of, ..)| Some(*of) == potential);
        let places = self.project_session().and_then(|s| match infeed {
            Some(mark) => {
                let here = picked.and_then(|(_, f, idx)| s.infeed_place(f, idx)?.here);
                let (page, rep) = s.mark_drawn_at(here.map_or(mark, |infeed| infeed.mark))?;
                Some((page, vec![rep]))
            }
            None => s.unfed_terminals(potential),
        });
        let Some((page, places)) = places else {
            return match infeed {
                Some(_) => failed(key!("error-bad-param"), &["infeed"]),
                // The marks float on the page on show, so it must be one that takes them.
                None => match crate::actions::editable_page(self) {
                    Ok(()) => self.float_supply(&Map::new()),
                    Err(reason) => Outcome::Refused { reason },
                },
            };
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
        let change = SelectionChange::Replace(places.into_iter().map(EntityRef).collect());
        if self.tools.selection.apply(&change) {
            self.announce_selection();
        }
        run_handler!(self, "ip.supply_in", &Map::new())
    }
}
