// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until start is converted, a forward goes through `ShellModel`.

use std::path::Path;

use ew_api::import::ImportBatch;

use super::Whole;
use crate::shell::start::eplan_import::ReportAsked;
use crate::shell::{Outcome, ShellModel};

impl Whole {
    /// [`ShellModel::report_read`]: the end of a report's read, which its job hands back.
    pub(in crate::shell) fn report_read(
        &mut self,
        name: &str,
        dir: &Path,
        batch: Result<ImportBatch, String>,
        asked: &ReportAsked,
    ) -> Outcome {
        ShellModel::report_read(&mut self.shell, name, dir, batch, asked)
    }
}
