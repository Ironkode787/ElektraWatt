// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until schematic is converted, a forward goes through `ShellModel`.

use std::sync::Arc;

use ew_api::output::{BusSymbolShape, CatalogueInterface, PlaceCatalogue, Uuid};
use serde_json::Value;

use super::Whole;
use crate::shell::{Outcome, ShellModel};
use crate::tools::{PickerMode, Tool, ToolCx};

impl Whole {
    /// [`ShellModel::with_tool`].
    pub(in crate::shell) fn with_tool<R>(
        &mut self,
        f: impl FnOnce(&mut dyn Tool, &ToolCx<'_>) -> R,
    ) -> Option<R> {
        ShellModel::with_tool(&mut self.shell, f)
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
}
