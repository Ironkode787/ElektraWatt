// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until schematic is converted, a forward goes through `ShellModel`.

use std::sync::Arc;

use ew_api::output::{BusSymbolShape, CatalogueInterface, PlaceCatalogue, Uuid};
use serde_json::Value;

use super::Whole;
use crate::shell::{FormDialog, Outcome, ShellModel};
use crate::strings::Key;
use crate::tools::{PickerMode, Tool, ToolCx};

impl Whole {
    /// [`ShellModel::with_tool`].
    pub(in crate::shell) fn with_tool<R>(
        &mut self,
        f: impl FnOnce(&mut dyn Tool, &ToolCx<'_>) -> R,
    ) -> Option<R> {
        ShellModel::with_tool(&mut self.shell, f)
    }
    /// [`ShellModel::terminal_part_note`].
    pub(in crate::shell) fn terminal_part_note(&self) -> Option<&str> {
        ShellModel::terminal_part_note(&self.shell)
    }
    /// [`ShellModel::catalogue`].
    pub(in crate::shell) fn catalogue(&mut self) -> Option<Arc<PlaceCatalogue>> {
        ShellModel::catalogue(&mut self.shell)
    }
    /// [`ShellModel::commit_from_host`].
    pub(in crate::shell) fn commit_from_host(&mut self, cmd: &dyn ew_api::DynCommand) -> Outcome {
        ShellModel::commit_from_host(&mut self.shell, cmd)
    }
    /// [`ShellModel::join_device_ref`].
    pub(in crate::shell) fn join_device_ref(&self, text: &str) -> Result<Uuid, String> {
        ShellModel::join_device_ref(&self.shell, text)
    }
    /// [`ShellModel::arm_ports`].
    pub(in crate::shell) fn arm_ports(
        &mut self,
        cat: &PlaceCatalogue,
        target: Value,
        label: String,
        interfaces: &[CatalogueInterface],
        shape: BusSymbolShape,
        part: Option<Uuid>,
    ) -> Outcome {
        ShellModel::arm_ports(&mut self.shell, cat, target, label, interfaces, shape, part)
    }
    /// [`ShellModel::arm_part_ports`].
    pub(in crate::shell) fn arm_part_ports(
        &mut self,
        cat: &PlaceCatalogue,
        pi: usize,
        letter: Option<String>,
    ) -> Outcome {
        ShellModel::arm_part_ports(&mut self.shell, cat, pi, letter)
    }
    /// [`ShellModel::arm_terminal_box`].
    pub(in crate::shell) fn arm_terminal_box(&mut self, terminal: Uuid) -> Outcome {
        ShellModel::arm_terminal_box(&mut self.shell, terminal)
    }
    /// [`ShellModel::act_open_picker`], with a mode that has no row of its own (Black box).
    pub(crate) fn act_open_picker(&mut self, mode: PickerMode) -> Outcome {
        ShellModel::act_open_picker(&mut self.shell, mode)
    }
    /// [`ShellModel::bus_part_made`].
    pub(in crate::shell) fn bus_part_made(&mut self, form: FormDialog, number: &str, field: &'static str) {
        ShellModel::bus_part_made(&mut self.shell, form, number, field)
    }
    /// [`ShellModel::cable_type_made`].
    pub(in crate::shell) fn cable_type_made(&mut self, form: FormDialog, number: &str) {
        ShellModel::cable_type_made(&mut self.shell, form, number)
    }
    /// [`ShellModel::device_row_what`].
    pub(in crate::shell) fn device_row_what(&self, device: Uuid) -> String {
        ShellModel::device_row_what(&self.shell, device)
    }
    /// [`ShellModel::strip_editor_shown`].
    pub(crate) fn strip_editor_shown(&self) -> Result<(), Key<'static>> {
        ShellModel::strip_editor_shown(&self.shell)
    }
    /// [`ShellModel::take_back_new_page`].
    pub(crate) fn take_back_new_page(&mut self, back: Option<&str>) {
        ShellModel::take_back_new_page(&mut self.shell, back)
    }
}
