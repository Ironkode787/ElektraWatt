// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The properties area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until properties is converted, a forward goes through `ShellModel`.

use ew_api::output::Uuid;

use super::Whole;
use crate::properties::PropertiesState;
use crate::shell::{Outcome, ShellModel};

impl Whole {
    /// [`ShellModel::tag_rename_commit`].
    pub(in crate::shell) fn tag_rename_commit(&mut self, device: Uuid, text: &str) -> Outcome {
        ShellModel::tag_rename_commit(&mut self.shell, device, text)
    }
    /// [`ShellModel::sync_properties`].
    pub(in crate::shell) fn sync_properties(&mut self) {
        ShellModel::sync_properties(&mut self.shell)
    }
    /// [`ShellModel::ensure_row_visible`].
    pub(in crate::shell) fn ensure_row_visible(&mut self, key: &str, open_advanced: bool) {
        ShellModel::ensure_row_visible(&mut self.shell, key, open_advanced)
    }
    /// [`ShellModel::property_grid`].
    pub(in crate::shell) fn property_grid(&self) -> &PropertiesState {
        ShellModel::property_grid(&self.shell)
    }
    /// [`ShellModel::properties_filter`].
    pub(in crate::shell) fn properties_filter(&self) -> &str {
        ShellModel::properties_filter(&self.shell)
    }
    /// [`ShellModel::tag_rename_sheet`].
    pub(in crate::shell) fn tag_rename_sheet(&mut self, device: Uuid) -> Option<String> {
        ShellModel::tag_rename_sheet(&mut self.shell, device)
    }
}
