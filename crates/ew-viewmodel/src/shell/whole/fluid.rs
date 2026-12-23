// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area's face: what it offers the frame and the other areas, one forward each through fluid's lens (ADR-0035
//! amendment 5, decision 6, test 6).

use ew_api::output::Uuid;

use super::Whole;
use crate::actions::ActionItem;
use crate::shell::fluid;
use crate::shell::{FormDialog, Outcome};
use crate::tools::CellFill;

impl Whole {
    /// fluid's `fluid_page_here`.
    pub(in crate::shell) fn fluid_page_here(&mut self) -> Outcome {
        self.lens_mut::<fluid::State>().fluid_page_here()
    }
    /// fluid's `new_fluid_page`.
    pub(in crate::shell) fn new_fluid_page(&mut self) -> String {
        self.lens_mut::<fluid::State>().new_fluid_page()
    }
    /// fluid's `act_tool_fluid_line`.
    pub(crate) fn act_tool_fluid_line(&mut self, p: &serde_json::Map<String, serde_json::Value>) -> Outcome {
        self.lens_mut::<fluid::State>().act_tool_fluid_line(p)
    }
    /// fluid's `tube_card`.
    pub fn tube_card(&self) -> Option<fluid::TubeCard> {
        self.lens::<fluid::State>().tube_card()
    }
    /// Screw it in, where a selected tube can be: in the menu of a tube and in the head of its Properties.
    pub fn screw_in_link(&self) -> Option<ActionItem> {
        let fluid = self.lens::<fluid::State>();
        (!fluid.selected_to_screw_in().is_empty()).then(|| self.menu_item("fluid.screw_in"))?
    }
    /// fluid's `table_notes`.
    pub fn table_notes(&self, kind: ew_api::output::NavKind) -> Vec<String> {
        self.lens::<fluid::State>().table_notes(kind)
    }
    /// fluid's `fitting_cell_offers`.
    pub fn fitting_cell_offers(&self) -> Vec<(String, String)> {
        self.lens::<fluid::State>().fitting_cell_offers()
    }
    /// fluid's `fill_cell`.
    pub(in crate::shell) fn fill_cell(&mut self, fill: CellFill, part: Uuid) -> Outcome {
        self.lens_mut::<fluid::State>().fill_cell(fill, part)
    }
    /// fluid's `refresh_sensor_adds`.
    pub(crate) fn refresh_sensor_adds(&mut self) {
        self.lens_mut::<fluid::State>().refresh_sensor_adds()
    }
    /// fluid's `sensor_adds_note`.
    pub(crate) fn sensor_adds_note(&self, form: &FormDialog) -> Option<String> {
        self.lens::<fluid::State>().sensor_adds_note(form)
    }
    /// fluid's `apply_drive_card`.
    pub(in crate::shell) fn apply_drive_card(&mut self, card: crate::properties::Card) -> Outcome {
        self.lens_mut::<fluid::State>().apply_drive_card(card)
    }
    /// fluid's `drive_selected`.
    pub(crate) fn drive_selected(&self) -> Vec<fluid::DriveAt> {
        self.lens::<fluid::State>().drive_selected()
    }
    /// fluid's `drive_view_back`.
    pub(in crate::shell) fn drive_view_back(&mut self) {
        self.lens_mut::<fluid::State>().drive_view_back()
    }
    /// fluid's `drive_in_view`.
    pub(crate) fn drive_in_view(&mut self, group: usize) {
        self.lens_mut::<fluid::State>().drive_in_view(group)
    }
    /// fluid's `drive_marks`.
    pub fn drive_marks(&self, group: usize) -> fluid::DriveMarks {
        self.lens::<fluid::State>().drive_marks(group)
    }
}
