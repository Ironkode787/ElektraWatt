// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! plc's entries of the context menu and of a navigator row's menu (ADR-0035 amendment 5, decision 5): the builders
//! whose entries are all plc's, which the whole's assembler (`row_fits`, `device_fits` in `shell/context_menu.rs`)
//! calls through plc's lens where they stood.

use ew_api::commands::{Command as _, ConvertManualToAuto, FreezeAddresses, Readdress};
use ew_api::output::Uuid;
use serde_json::{Value, json};

use crate::actions::ActionItem;
use crate::key;
use crate::shell::plc::State;
use crate::shell::whole::Area;
use crate::strings;
use crate::strings::Key;

impl Area<State> {
    /// A device's PLC entries, on its symbol on any page and on its rows in the Devices and Bus
    /// panels: a station offers Rack… (a valve terminal Positions…, a network switch nothing) and names its PLC; a bus
    /// device that belongs to no
    /// PLC offers Add to `<PLC>` for each PLC of the project and Add to a new PLC; a device whose bus ports are all
    /// passive (a switch, a plug) says in a disabled row why it takes no part.
    pub(in crate::shell) fn plc_entries(&self, device: Uuid, out: &mut Vec<ActionItem>) {
        use ew_api::output::PlcOffer;
        let Some(session) = self.project_session() else {
            return;
        };
        match session.plc_offer(device) {
            PlcOffer::Station(name) => {
                // A network switch belongs to its PLC with no rack.
                if !session.network_switch(device) {
                    let label = strings::text(self.rack_label(device)).to_owned();
                    out.extend(self.aimed(
                        "plc.rack_editor",
                        json!({ "station": device.to_string() }),
                        label,
                    ));
                }
                let label = strings::format(key!("canvas-plc-of"), &[&name]);
                out.extend(self.aimed("plc.add_to_plc", json!({ "device": device.to_string() }), label));
            }
            PlcOffer::BusDevice => {
                for (cfg, name) in session.plc_config_projects() {
                    let label = strings::format(key!("canvas-plc-add-to"), &[&name]);
                    let params = json!({ "device": device.to_string(), "config": cfg.to_string() });
                    out.extend(self.aimed("plc.add_to_plc", params, label));
                }
                let label = strings::text(key!("canvas-plc-add-new")).to_owned();
                out.extend(self.aimed("plc.add_to_plc", json!({ "device": device.to_string() }), label));
            }
            PlcOffer::Passive => out.extend(self.aimed(
                "plc.add_to_plc",
                json!({ "device": device.to_string() }),
                strings::text(key!("canvas-plc-add")).to_owned(),
            )),
            PlcOffer::None => {}
        }
    }

    /// The PLC panel's and the PLC grid's Addresses menu (so that Freeze addresses is not found only through
    /// the guide): the addressing commands of each configuration project, as its row's menu offers them, each label
    /// led by the configuration project's name when the project has more than one. Empty without one.
    pub fn plc_addressing_items(&self) -> Vec<ActionItem> {
        let cfgs = self
            .project_session()
            .map(ew_api::Session::plc_config_projects)
            .unwrap_or_default();
        let mut out = Vec::new();
        for (id, name) in &cfgs {
            let mut items = Vec::new();
            self.addressing_entries(json!({ "config_project": id.to_string() }), &mut items);
            if cfgs.len() > 1 {
                for i in &mut items {
                    i.label = format!("{name}: {}", i.label);
                }
            }
            out.extend(items);
        }
        out
    }

    /// The previewed addressing commands of a configuration project or a module (`scope` their parameters): Re-address…
    /// (`plc.readdress`, the preview lists every old and new address), Make manual addresses automatic…
    /// (`plc.convert_manual_to_auto`) and, for a configuration project, Freeze addresses… (`plc.freeze`).
    pub(in crate::shell) fn addressing_entries(&self, scope: Value, out: &mut Vec<ActionItem>) {
        let mut commands = vec![
            (Readdress::NAME, key!("menu-plc-readdress")),
            (ConvertManualToAuto::NAME, key!("menu-plc-convert-manual-to-auto")),
        ];
        if scope.get("config_project").is_some() {
            commands.push((FreezeAddresses::NAME, key!("menu-plc-freeze")));
        }
        for (name, words) in commands {
            let label = strings::text(words).to_owned();
            let params = json!({ "cmd": name, "params": scope });
            out.extend(self.aimed("plc.preview", params, label));
        }
    }

    /// Place here on a PLC part a side of which no page draws yet: first in its row's menu, greyed with the
    /// page to open while the page on show takes no side of it; none for a part drawn on every page it belongs on.
    /// Whether the entry was added.
    pub(in crate::shell) fn place_here_entry(&self, device: Uuid, out: &mut Vec<ActionItem>) -> bool {
        let Some(fits) = self.place_here(device) else {
            return false;
        };
        self.place_entry(device, fits.map(|_| ()), out);
        true
    }

    /// The Place here entry of `device`: enabled when `state` is, else greyed with its reason (shown beside it in the
    /// row's menu). The row's part decides, not the one under a station view's cursor.
    pub(in crate::shell) fn place_entry(
        &self,
        device: Uuid,
        state: Result<(), Key<'static>>,
        out: &mut Vec<ActionItem>,
    ) {
        let label = strings::text(key!("action-plc-module-place")).to_owned();
        let params = json!({ "device": device.to_string() });
        let state = match state {
            Ok(()) if !self.is_writable() => Err(key!("reason-read-only")),
            other => other,
        };
        out.extend(self.aimed("plc.module_place", params, label).map(|mut i| {
            i.enabled = state.is_ok();
            i.reason = state.err().map(|k| strings::text(k).to_owned());
            i
        }));
    }

    /// Draw the rest on pages of their own on a card that electrical pages draw in part (doc 10 §3.6); whether the
    /// entry was added.
    pub(in crate::shell) fn card_rest_entry(&self, card: Uuid, out: &mut Vec<ActionItem>) -> bool {
        if self.card_rest_station(card).is_none() {
            return false;
        }
        let label = strings::text(key!("action-plc-card-rest")).to_owned();
        out.extend(self.aimed("plc.card_rest", json!({ "card": card.to_string() }), label));
        true
    }

    /// Place here on a bus port's row that no page draws yet: its station's bus ports on the pointer on a bus
    /// page, else greyed with the page to open. None for a port drawn already.
    pub(in crate::shell) fn port_place_entry(&self, function: Uuid, out: &mut Vec<ActionItem>) {
        let Some(session) = self.project_session() else {
            return;
        };
        let station = {
            let q = session.query();
            let device = function
                .to_string()
                .parse()
                .ok()
                .and_then(|id| q.functions().get(id)?.device.map(|d| d.as_uuid()));
            device.and_then(|d| session.plc_station_of(d))
        };
        let Some(station) = station else {
            return;
        };
        let state = match self.place_here(station) {
            Some(Ok("bus")) => Ok(()),
            Some(_) if self.bus_side_undrawn(station) => Err(key!("reason-place-bus")),
            _ => return,
        };
        self.place_entry(station, state, out);
    }

    /// A waiting card's own entries: Attach to `<station>` for each station that takes cards, so that a card listed
    /// under Modules without a station says on its own row where it can go.
    pub(in crate::shell) fn attach_entries(&self, card: Uuid, out: &mut Vec<ActionItem>) {
        let Some(session) = self.project_session() else {
            return;
        };
        if !session.plc_cards_without_cpu().iter().any(|(c, _)| *c == card) {
            return;
        }
        for (station, tag) in session.plc_stations_for_cards() {
            let label = strings::format(key!("action-plc-attach-to"), &[&tag]);
            out.extend(self.aimed(
                "plc.attach_cards",
                json!({ "station": station.to_string(), "card": card.to_string() }),
                label,
            ));
        }
    }
}
