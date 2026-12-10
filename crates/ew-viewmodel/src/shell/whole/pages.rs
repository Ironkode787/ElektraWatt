// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until pages is converted, a forward goes through `ShellModel`.

use ew_api::checks::IntegrityItem;

use super::Whole;
use crate::shell::ShellModel;

impl Whole {
    /// [`ShellModel::revision_opened`].
    pub(in crate::shell) fn revision_opened(&mut self, integrity: Vec<IntegrityItem>) {
        ShellModel::revision_opened(&mut self.shell, integrity)
    }
}
