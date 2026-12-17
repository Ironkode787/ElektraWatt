// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC and Fluid tabs' own entries (doc 16a §5.3): each runs an action the window already has with the
//! parameters of its discipline, so that nothing of the two disciplines is reached through a menu or a row menu only.
//!
//! - **The workspace switch** (`plc.workspace`, `fluid.workspace`): loads the discipline's workspace, or Schematic
//!   when it is the active one.
//! - **The guide** (`plc.guide`, `fluid.guide`): the discipline's how-to guide (`help.documentation {topic}`).
//! - **A panel** (`plc.grid`, `bus.panel`, `fluid.tubes`, `fluid.media`, `fluid.air`): shows the
//!   navigator, or hides it when it is shown (`navigator.show {kind, on}`); one docked behind another tab comes to the
//!   front, and the status bar says so.
//! - **A page** (`bus.page_new`, `fluid.page_new`): New page… with the page type chosen.
//! - **A picker** (`fluid.symbol`, `fluid.air_supply`, `fluid.valve_terminal`): the symbol or device browser opened
//!   at the discipline's things.
//! - **Place port** (`bus.place_port {device, port}`): a port the Bus panel lists as not drawn yet, as its row does.

use serde_json::{Map, Value, json};

use super::{Outcome, failed, string_param};
use crate::key;
use crate::navigators::NavKind;
use crate::shell::Frame;
use crate::shell::whole::{Whole, run_handler};
use crate::tools::PickerMode;

/// A JSON object value as a parameter map.
fn params(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

impl Frame {
    /// The workspace switch of a discipline: loads `name`, or Schematic when `name` is the active workspace.
    pub(crate) fn act_discipline_workspace(&mut self, name: &str) -> Outcome {
        let to = if self.workspace() == name {
            crate::settings::DEFAULT_WORKSPACE
        } else {
            name
        };
        self.act_workspace_load(&params(json!({ "name": to })))
    }
}

impl Whole {
    /// The guide of a discipline: the help topic `topic`.
    pub(crate) fn act_discipline_guide(&mut self, topic: &str) -> Outcome {
        run_handler!(self, "help.documentation", &params(json!({ "topic": topic })))
    }
}

impl Frame {
    /// Shows the navigator `kind`, or hides it when it is shown. Docked behind another tab, or in a collapsed column, it
    /// comes to the front instead and the status bar says so (a panel button must not close a panel
    /// out of sight). Brought forward over another tab it takes the keyboard; where only its collapsed column comes
    /// back, the keyboard stays where it is (doc 16 §4.4).
    pub(crate) fn act_discipline_panel(&mut self, kind: NavKind) -> Outcome {
        let pane = crate::layout::PaneKind::Navigator(kind);
        let left = !crate::layout::PaneKind::BOTTOM.contains(&pane);
        let behind = self.layout().shown_in_place_of(pane) != Some(pane);
        let hidden = behind || (left && self.chrome.rail_collapsed);
        if self.navigator_open(kind) && hidden {
            let layout = self.layout().showing(pane);
            self.replace_layout(layout);
            if left {
                self.chrome.rail_collapsed = false;
            }
            if behind {
                self.focus = Some(super::Focus::Navigator(kind));
            }
            let name = crate::strings::keyed(pane.title_key(), Vec::new());
            let epoch = self.project.as_ref().map(|p| p.epoch);
            self.status_note = Some((
                crate::strings::keyed(key!("status-panel-front"), vec![name.into()]).into(),
                epoch,
                self.revision(),
                None,
            ));
            return Outcome::Done;
        }
        let on = !self.navigator_open(kind);
        self.act_navigator_show(&params(json!({ "kind": kind.word(), "on": on })))
    }
}

impl Whole {
    /// New page… with the page type `kind` chosen.
    pub(crate) fn act_discipline_page(&mut self, kind: &str) -> Outcome {
        self.act_page_new(&params(json!({ "type": kind })))
    }

    /// New part… with What is it? brought into view at its group `group` (Fluid ▸ New pneumatic part…).
    pub(crate) fn act_discipline_part_new(&mut self, group: ew_api::parts::StartGroup) -> Outcome {
        self.lens_mut::<crate::shell::parts::State>()
            .act_parts_new(&params(json!({ "group": group.name() })))
    }

    /// The Fluid tab's device browser at `category` (`AirPreparation`), on a fluid page: the one shown, else the nearest,
    /// else one made then ([`crate::shell::whole::Whole::fluid_page_here`]).
    pub(crate) fn act_fluid_picker(&mut self, category: &str) -> Outcome {
        match self.fluid_page_here() {
            Outcome::Done => self.act_discipline_picker(PickerMode::Parts, category),
            other => other,
        }
    }

    /// The browser of `mode` opened at the function category `category` (`AirPreparation`).
    pub(crate) fn act_discipline_picker(&mut self, mode: PickerMode, category: &str) -> Outcome {
        let out = self.act_open_picker(mode);
        if out != Outcome::Done {
            return out;
        }
        run_handler!(self, "picker.category", &params(json!({ "to": category })))
    }
}

impl Frame {
    /// The PLC stations with their tags, in natural order of the tag: the PLC tab's Rack and slots… lists them, as each
    /// station's row of the PLC panel offers it.
    pub(crate) fn plc_stations(&self) -> Vec<(ew_api::output::Uuid, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let mut out: Vec<(ew_api::output::Uuid, String)> = session
            .query()
            .devices()
            .iter()
            .filter(|(_, d)| d.aspects.plc_station.is_some())
            .map(|(id, _)| {
                let id = id.as_uuid();
                (id, session.device_tag(id).unwrap_or_default())
            })
            .collect();
        out.sort_by(|a, b| super::natural::natural_cmp(&a.1, &b.1));
        out
    }

    /// On a bus-topology page in front, the stations and bus devices of the project with a bus interface that page
    /// does not draw yet, with their tags, in natural order of the tag: what Put a station on this page lists.
    /// With `part`, only the PLC stations of that part copy (the device browser placing it asks first); on an
    /// electrical page in front, with `part`, the PLC stations and modules of that part copy that no electrical page
    /// draws yet (one drawn so far on a bus page only, or made in a rack). Empty on any other page.
    pub(crate) fn stations_off_page(
        &self,
        part: Option<ew_api::output::Uuid>,
    ) -> Vec<(ew_api::output::Uuid, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let Some(row) = self.page_rows().get(self.page_index()) else {
            return Vec::new();
        };
        // The devices of the part (every device without one), each with whether it is a PLC station.
        let devices: Vec<(ew_api::output::Uuid, bool)> = session
            .query()
            .devices()
            .iter()
            .filter(|(_, d)| part.is_none_or(|part| d.parts.iter().any(|u| u.part.copy.as_uuid() == part)))
            .map(|(id, d)| (id.as_uuid(), d.aspects.plc_station.is_some()))
            .collect();
        let ids: Vec<ew_api::output::Uuid> = match (&row.kind, part) {
            (ew_api::PageType::BusTopology, _) => devices
                .into_iter()
                .filter(|(_, station)| part.is_none() || *station)
                .map(|(id, _)| id)
                .filter(|id| !session.undrawn_interfaces(*id, &row.folio).is_empty())
                .collect(),
            (k, Some(_)) if k.is_schematic() => devices
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| {
                    session
                        .plc_station_of(*id)
                        .is_some_and(|station| session.off_electrical_pages(station).contains(id))
                })
                .collect(),
            _ => return Vec::new(),
        };
        let mut out: Vec<(ew_api::output::Uuid, String)> = ids
            .into_iter()
            .map(|id| (id, session.device_tag(id).unwrap_or_default()))
            .collect();
        out.sort_by(|a, b| super::natural::natural_cmp(&a.1, &b.1));
        out
    }
}

impl Whole {
    /// `bus.place_port {device, port}`: Place port of a port not drawn yet, on a bus-topology page.
    pub(crate) fn act_bus_place_port(&mut self, p: &Map<String, Value>) -> Outcome {
        let get = |name: &str| match string_param(p, name) {
            Ok(Some(v)) => Ok(v.to_owned()),
            Ok(None) => Err(failed(key!("error-missing-param"), &[name])),
            Err(e) => Err(e),
        };
        let device = or_return!(get("device"));
        let port = or_return!(get("port"));
        self.place_undrawn_port(&device, &port)
    }
}
