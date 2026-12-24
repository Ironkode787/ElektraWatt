// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The properties area's face: what it offers the frame, the other areas and the window, one forward each through
//! properties' lens (ADR-0035 amendment 5, decision 6, test 6).

use std::collections::BTreeSet;

use ew_api::{CmdError, DynCommand};
use ew_dl::EntityRef;
use serde_json::{Map, Value};

use super::Whole;
use crate::navigators::NavKind;
use crate::properties::{
    Block, PropRow, PropertiesState, PropertySheet, RowMenuItem, SheetSection, VisibleRow,
};
use crate::shell::Outcome;
use crate::shell::properties;
use crate::tools::PreviewRefusal;

impl Whole {
    /// properties' `cable_row`.
    pub fn cable_row(&self, key: &str) -> Option<String> {
        self.lens::<properties::State>().cable_row(key)
    }
    /// properties' `commit_value`.
    pub(in crate::shell) fn commit_value(
        &mut self,
        key: &str,
        value: Value,
        typed: String,
        notes: Vec<String>,
    ) -> Outcome {
        self.lens_mut::<properties::State>()
            .commit_value(key, value, typed, notes)
    }
    /// properties' `cp_menu`.
    pub fn cp_menu(&self, cp: ew_api::output::Uuid) -> Vec<crate::actions::ActionItem> {
        self.lens::<properties::State>().cp_menu(cp)
    }
    /// properties' `cp_unused`.
    pub fn cp_unused(&self, function: ew_api::output::Uuid, idx: u16) -> bool {
        self.lens::<properties::State>().cp_unused(function, idx)
    }
    /// properties' `ensure_row_visible`.
    pub(in crate::shell) fn ensure_row_visible(&mut self, key: &str, open_advanced: bool) {
        self.lens_mut::<properties::State>()
            .ensure_row_visible(key, open_advanced)
    }
    /// properties' `fetch_sheet`.
    pub(in crate::shell) fn fetch_sheet(&self, ids: &[EntityRef]) -> PropertySheet {
        self.lens::<properties::State>().fetch_sheet(ids)
    }
    /// properties' `joined_toast`.
    pub(in crate::shell) fn joined_toast(
        &self,
        rep: ew_api::output::Uuid,
        notices: &[String],
    ) -> Option<String> {
        self.lens::<properties::State>().joined_toast(rep, notices)
    }
    /// properties' `nav_rename_error`.
    pub fn nav_rename_error(&self) -> Option<(String, Option<&crate::properties::TagProposal>)> {
        self.lens::<properties::State>().nav_rename_error()
    }
    /// properties' `notice_sentences`.
    pub(in crate::shell) fn notice_sentences(&self) -> Vec<String> {
        self.lens::<properties::State>().notice_sentences()
    }
    /// properties' `properties_cp_point`.
    pub fn properties_cp_point(&self) -> Option<(i64, i64)> {
        self.lens::<properties::State>().properties_cp_point()
    }
    /// properties' `properties_filter`.
    pub fn properties_filter(&self) -> &str {
        self.lens::<properties::State>().properties_filter()
    }
    /// properties' `properties_layout`.
    pub fn properties_layout(&self) -> Vec<Block<'_>> {
        self.lens::<properties::State>().properties_layout()
    }
    /// properties' `properties_layout_open`.
    pub fn properties_layout_open(&self) -> Vec<Block<'_>> {
        self.lens::<properties::State>().properties_layout_open()
    }
    /// properties' `properties_row`.
    pub fn properties_row(&self) -> Option<String> {
        self.lens::<properties::State>().properties_row()
    }
    /// properties' `properties_rows`.
    pub fn properties_rows(&self) -> Vec<VisibleRow<'_>> {
        self.lens::<properties::State>().properties_rows()
    }
    /// properties' `properties_show_advanced`.
    pub fn properties_show_advanced(&self) -> bool {
        self.lens::<properties::State>().properties_show_advanced()
    }
    /// properties' `properties_shown`.
    pub fn properties_shown(&self) -> bool {
        self.lens::<properties::State>().properties_shown()
    }
    /// properties' `properties_toggled`.
    pub fn properties_toggled(&self) -> BTreeSet<String> {
        self.lens::<properties::State>().properties_toggled()
    }
    /// properties' `property_edit_hint`.
    pub fn property_edit_hint(&self) -> Option<String> {
        self.lens::<properties::State>().property_edit_hint()
    }
    /// properties' `property_grid`.
    pub fn property_grid(&self) -> &PropertiesState {
        self.lens::<properties::State>().property_grid()
    }
    /// properties' `props_find`.
    pub(in crate::shell) fn props_find(&self, key: &str) -> Option<(SheetSection, PropRow)> {
        self.lens::<properties::State>().props_find(key)
    }
    /// properties' `props_go_to_source`.
    pub(in crate::shell) fn props_go_to_source(&mut self, key: &str) -> Outcome {
        self.lens_mut::<properties::State>().props_go_to_source(key)
    }
    /// properties' `props_row_param`.
    pub(in crate::shell) fn props_row_param(&self, p: &Map<String, Value>) -> Result<String, Outcome> {
        self.lens::<properties::State>().props_row_param(p)
    }
    /// properties' `refusal`.
    pub(in crate::shell) fn refusal(&self, e: &CmdError, section: Option<&SheetSection>) -> PreviewRefusal {
        self.lens::<properties::State>().refusal(e, section)
    }
    /// properties' `row_menu`.
    pub fn row_menu(&self, key: &str) -> Vec<RowMenuItem> {
        self.lens::<properties::State>().row_menu(key)
    }
    /// properties' `run_logged_or_commit`.
    pub(in crate::shell) fn run_logged_or_commit(
        &mut self,
        cmd: &dyn DynCommand,
        section: Option<&SheetSection>,
    ) -> (Outcome, Vec<String>) {
        self.lens_mut::<properties::State>()
            .run_logged_or_commit(cmd, section)
    }
    /// properties' `sync_properties`.
    pub(in crate::shell) fn sync_properties(&mut self) {
        self.lens_mut::<properties::State>().sync_properties()
    }
    /// properties' `table_edit_hint`.
    pub fn table_edit_hint(&self, kind: NavKind) -> Option<String> {
        self.lens::<properties::State>().table_edit_hint(kind)
    }
    /// properties' `tag_rename_commit`.
    pub(in crate::shell) fn tag_rename_commit(
        &mut self,
        device: ew_api::output::Uuid,
        text: &str,
    ) -> Outcome {
        self.lens_mut::<properties::State>()
            .tag_rename_commit(device, text)
    }
    /// properties' `tag_rename_sheet`.
    pub(in crate::shell) fn tag_rename_sheet(&mut self, device: ew_api::output::Uuid) -> Option<String> {
        self.lens_mut::<properties::State>().tag_rename_sheet(device)
    }
    /// properties' `property_typed`.
    pub(in crate::shell) fn property_typed(&mut self, row: &str, text: &str) {
        self.lens_mut::<properties::State>().property_typed(row, text)
    }
    /// properties' `sheet_records`.
    pub fn sheet_records(&self) -> Vec<ew_api::output::Uuid> {
        self.lens::<properties::State>().sheet_records()
    }
    /// properties' `shows_row_of`.
    pub(in crate::shell) fn shows_row_of(&self, of: &[ew_api::output::Uuid], row: &str) -> bool {
        self.lens::<properties::State>().shows_row_of(of, row)
    }
}
