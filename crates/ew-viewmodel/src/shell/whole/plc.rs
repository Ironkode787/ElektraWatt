// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plc area's face: what it offers the frame, the other areas and the window, one forward each through plc's lens
//! (ADR-0035 amendment 5, decision 6, test 6).

use std::sync::Arc;

use ew_api::AnyCommand;
use ew_api::commands::PasteFragment;
use ew_api::output::{RackView, Uuid};
use serde_json::Value;

use super::Whole;
use crate::actions::ActionItem;
use crate::area::{StationDraft, StationTab};
use crate::shell::plc;
use crate::shell::plc::station::{StationPart, StationShown, StationTodo};

impl Whole {
    /// plc's `station_tab`.
    pub fn station_tab(&self) -> Option<&StationTab> {
        self.lens::<plc::State>().station_tab()
    }
    /// plc's `station_draft`.
    pub fn station_draft(&self) -> Option<&StationDraft> {
        self.lens::<plc::State>().station_draft()
    }
    /// plc's `rack_view`.
    pub fn rack_view(&self, station: Uuid) -> Option<RackView> {
        self.lens::<plc::State>().rack_view(station)
    }
    /// plc's `shown_rack`.
    pub fn shown_rack(&self) -> Option<RackView> {
        self.lens::<plc::State>().shown_rack()
    }
    /// plc's `station_shown`.
    pub fn station_shown(&self) -> Option<Arc<StationShown>> {
        self.lens::<plc::State>().station_shown()
    }
    /// plc's `positions_shown`.
    pub fn positions_shown(&self) -> bool {
        self.lens::<plc::State>().positions_shown()
    }
    /// plc's `station_shown_of`.
    pub fn station_shown_of(&self, tab: &StationTab) -> Option<Arc<StationShown>> {
        self.lens::<plc::State>().station_shown_of(tab)
    }
    /// plc's `station_catalogue`.
    pub fn station_catalogue(&self) -> Vec<StationPart> {
        self.lens::<plc::State>().station_catalogue()
    }
    /// plc's `station_candidates`.
    pub fn station_candidates(&self) -> Vec<(Uuid, String)> {
        self.lens::<plc::State>().station_candidates()
    }
    /// plc's `station_device`.
    pub fn station_device(&self) -> Option<Uuid> {
        self.lens::<plc::State>().station_device()
    }
    /// plc's `station_todo`.
    pub fn station_todo(&self) -> Vec<StationTodo> {
        self.lens::<plc::State>().station_todo()
    }
    /// plc's `last_station`.
    pub fn last_station(&self) -> Option<Uuid> {
        self.lens::<plc::State>().last_station()
    }
    /// plc's `terminal_kind_words`.
    pub fn terminal_kind_words(&self, device: Uuid) -> Option<String> {
        self.lens::<plc::State>().terminal_kind_words(device)
    }
    /// plc's `schematic_pages`.
    pub fn schematic_pages(&self) -> Vec<(String, String)> {
        self.lens::<plc::State>().schematic_pages()
    }
    /// plc's `bus_pages`.
    pub fn bus_pages(&self) -> Vec<(String, String)> {
        self.lens::<plc::State>().bus_pages()
    }
    /// plc's `plc_addressing_items`.
    pub fn plc_addressing_items(&self) -> Vec<ActionItem> {
        self.lens::<plc::State>().plc_addressing_items()
    }
    /// plc's `station_channel_cursor`.
    pub fn station_channel_cursor(&self) -> Option<(Uuid, &'static str)> {
        self.lens::<plc::State>().station_channel_cursor()
    }
    /// plc's `step_channel_cursor`.
    pub(in crate::shell) fn step_channel_cursor(&mut self, dx: i64, dy: i64) -> bool {
        self.lens_mut::<plc::State>().step_channel_cursor(dx, dy)
    }
    /// plc's `drop_gone_stations`.
    pub(in crate::shell) fn drop_gone_stations(&mut self) {
        self.lens_mut::<plc::State>().drop_gone_stations()
    }
    /// plc's `free_folio`.
    pub(in crate::shell) fn free_folio(&self, kind: &str) -> String {
        self.lens::<plc::State>().free_folio(kind)
    }
    /// plc's `plc_config_projects`.
    pub fn plc_config_projects(&self) -> Vec<(Uuid, String)> {
        self.lens::<plc::State>().plc_config_projects()
    }
    /// plc's `redrawn_tags`.
    pub(in crate::shell) fn redrawn_tags(&self, command: &AnyCommand) -> Vec<(Uuid, String)> {
        self.lens::<plc::State>().redrawn_tags(command)
    }
    /// plc's `pasted_tags`.
    pub(in crate::shell) fn pasted_tags(&self, records: &[Value]) -> Vec<(Uuid, String)> {
        self.lens::<plc::State>().pasted_tags(records)
    }
    /// plc's `retagged_words`.
    pub(in crate::shell) fn retagged_words(&self, name: &str, before: &[(Uuid, String)]) -> Option<String> {
        self.lens::<plc::State>().retagged_words(name, before)
    }
    /// plc's `moved_words`.
    pub(in crate::shell) fn moved_words(&self, back: &[Uuid], paste: &PasteFragment) -> Option<String> {
        self.lens::<plc::State>().moved_words(back, paste)
    }
    /// plc's `retagged`.
    pub(in crate::shell) fn retagged(&self, before: &[(Uuid, String)]) -> Vec<(Uuid, String, String)> {
        self.lens::<plc::State>().retagged(before)
    }
}
