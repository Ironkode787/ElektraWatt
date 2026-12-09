// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The properties area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until properties is converted, a forward goes through `ShellModel`.

use ew_api::output::Uuid;

use super::Whole;
use crate::shell::{Outcome, ShellModel};

impl Whole {
    /// [`ShellModel::tag_rename_commit`].
    pub(in crate::shell) fn tag_rename_commit(&mut self, device: Uuid, text: &str) -> Outcome {
        ShellModel::tag_rename_commit(&mut self.shell, device, text)
    }
    /// [`ShellModel::tag_rename_sheet`].
    pub(in crate::shell) fn tag_rename_sheet(&mut self, device: Uuid) -> Option<String> {
        ShellModel::tag_rename_sheet(&mut self.shell, device)
    }
}
