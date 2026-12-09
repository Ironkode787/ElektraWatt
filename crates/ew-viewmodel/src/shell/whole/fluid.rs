// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until fluid is converted, a forward goes through `ShellModel`.

use super::Whole;
use crate::shell::ShellModel;

impl Whole {
    /// [`ShellModel::new_fluid_page`].
    pub(in crate::shell) fn new_fluid_page(&mut self) -> String {
        ShellModel::new_fluid_page(&mut self.shell)
    }
}
