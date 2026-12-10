// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Supply comes in here… (`ip.supply_in`): the selected interruption points are where the supply enters the
//! drawing set from another one (L1, L2, L3, N, PE from another drawing). The supply that comes in is an external
//! reference: the action's form proposes where it comes from (the project supply's origin, else a location named
//! after the supply) and the device there (the feeder's strip), a field left empty being not known (an address alone,
//! or a far end not known: signals from another cabinet), and Apply is one `ip.supply_in`: the location node
//! where the project lacks it, the reference, the points' `ip.external`, and the supply's origin where it has none.
//! The points then print what an external point prints, and pair with nothing, so the unpaired point's finding is
//! gone. On points that all have the mark it is Where the supply comes from…, whose form shows where they come from
//! now and moves them to the place and device typed, with Remove the supply mark beside it in the right-click
//! menu, which takes the mark off.

use ew_api::AnyCommand;
use ew_api::commands::MarkSupplyIn;
use ew_api::output::{Id, Uuid};
use serde_json::{Map, Value, json};

use super::State;
use crate::actions::ActionItem;
use crate::key;
use crate::shell::whole::Area;
use crate::shell::{Dialog, FormDialog, FormField, Mode, Outcome, flag};
use crate::strings;
use crate::tools::{EntityKind, selection_kinds};

/// The action.
const SUPPLY_IN: &str = "ip.supply_in";

impl Area<State> {
    /// The selected interruption points of the page shown (their functions) and whether every one has the supply
    /// mark already; `None` when the selection holds anything else or nothing.
    pub(super) fn selected_supply_points(&self) -> Option<(Vec<Uuid>, bool)> {
        let c = self.canvas()?;
        let t = &c.page().tables;
        let kinds = selection_kinds(&self.tools.selection, t);
        if kinds.is_empty() {
            return None;
        }
        let mut points = Vec::new();
        let mut marked = true;
        for (e, kind) in &kinds {
            if *kind != EntityKind::Rep {
                return None;
            }
            let rep = t.reps.iter().find(|r| r.id == e.0)?;
            marked &= rep.ip.as_ref()?.external;
            points.push(*rep.functions.first()?);
        }
        Some((points, marked))
    }

    /// Supply comes in here…, or Where the supply comes from… on points that all have the mark (its form shows where
    /// it comes from now, to change it), for the selected interruption points (the right-click menu's first
    /// entry for a point, and its Properties link); `None` for any other selection.
    pub fn supply_in_item(&self) -> Option<ActionItem> {
        let (_, marked) = self.selected_supply_points()?;
        let mut item = self.menu_item(SUPPLY_IN)?;
        if marked {
            item.label = strings::text(key!("supply-in-change")).to_owned();
        }
        Some(item)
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

    /// The form's proposals: where the project supply's origin is, when it names one, else a location named after
    /// the supply; and the device there, the origin's, else the feeder's terminal strip.
    pub(super) fn supply_in_proposal(&self) -> (String, String) {
        let proposal = || {
            (
                strings::text(key!("supply-in-location-proposal")).to_owned(),
                "-X0".to_owned(),
            )
        };
        let Some(project) = &self.project else {
            return proposal();
        };
        // Points that come from one place already show it, to change it.
        let points = self.selected_supply_points().map(|(p, _)| p).unwrap_or_default();
        if let Some(now) = project.session.supply_source(&points) {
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

    /// `ip.supply_in {location?, device?, remove?}` (see the module documentation). In the window without `location`
    /// and `device` its form opens with the proposals; headless a field not given takes its proposal. A field given
    /// empty is not known (doc 06 §3.5): the device alone is an address, neither is a far end not known. A selection of anything but
    /// interruption points is refused in words.
    pub(crate) fn act_supply_in(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some((points, _)) = self.selected_supply_points() else {
            return Outcome::refused(key!("reason-supply-in-select"));
        };
        let remove = flag(p, "remove");
        // Group these supply points, or take them out of their group.
        if let Some(join) = p.get("group").and_then(Value::as_bool) {
            let cmd = MarkSupplyIn {
                points: points.iter().copied().map(Id::from_uuid).collect(),
                location: None,
                device: None,
                remove: false,
                group: Some(join),
            };
            return self.commit_from_host(&cmd);
        }
        // A field given empty (or null) is not known (doc 06 §3.5: an address alone, or a far end not known); a field
        // not given takes the proposal.
        let given = |name: &str| {
            p.get(name).map(|v| {
                v.as_str()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
            })
        };
        let (mut location, mut device) = (given("location"), given("device"));
        if !remove && (location.is_none() || device.is_none()) {
            let (place, feeder) = self.supply_in_proposal();
            if self.mode == Mode::Gui && !self.in_form_of(SUPPLY_IN) {
                let field = |name: &'static str, label_key, value: String| FormField {
                    label: None,
                    name: name.into(),
                    label_key,
                    choices: &crate::shell::choices::NONE,
                    options: Vec::new(),
                    value,
                };
                let dialog = FormDialog {
                    action: SUPPLY_IN,
                    title_key: key!("supply-in-title"),
                    ok_key: key!("dialog-apply"),
                    fields: vec![
                        field("location", key!("supply-in-location"), place),
                        field("device", key!("supply-in-device"), feeder),
                    ],
                    error: None,
                    table: None,
                };
                return self.open_dialog(Dialog::Form(dialog));
            }
            location = location.or(Some(Some(place)));
            device = device.or(Some(Some(feeder)));
        }
        let mut params = json!({
            "points": points.iter().map(Uuid::to_string).collect::<Vec<_>>(),
            "remove": remove,
        });
        if !remove {
            params["location"] = Value::from(location.flatten());
            params["device"] = Value::from(device.flatten());
        }
        // The place and the device are what the form's fields hold: the engine reads and refuses them.
        let cmd = AnyCommand::named::<MarkSupplyIn>(params);
        let out = self.commit_from_host(&cmd);
        self.form_done(SUPPLY_IN, out)
    }
}
