// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until parts is converted, a forward goes through `ShellModel`.

use std::path::{Path, PathBuf};

use ew_api::catalog::ImportInput;

use super::Whole;
use crate::shell::parts::parts::EplanRead;
use crate::shell::parts_map::PartsMap;
use crate::shell::{Outcome, ShellModel};

impl Whole {
    /// [`ShellModel::reads_as_parts_table`].
    pub(in crate::shell) fn reads_as_parts_table(&self, path: &Path, input: &ImportInput) -> bool {
        ShellModel::reads_as_parts_table(&self.shell, path, input)
    }
    /// [`ShellModel::open_report_map`].
    pub(in crate::shell) fn open_report_map(&mut self, path: PathBuf, input: &ImportInput) -> Outcome {
        ShellModel::open_report_map(&mut self.shell, path, input)
    }
    /// [`ShellModel::parts_map`].
    pub fn parts_map(&self) -> Option<&PartsMap> {
        ShellModel::parts_map(&self.shell)
    }
    /// [`ShellModel::enter_place`].
    pub(crate) fn enter_place(&mut self) {
        ShellModel::enter_place(&mut self.shell)
    }
    /// [`ShellModel::eplan_set_read`]: the end of an EPLAN parts file's read, which its job hands back.
    pub(in crate::shell) fn eplan_set_read(
        &mut self,
        name: &str,
        input: ImportInput,
        terms: bool,
        read: Result<EplanRead, String>,
    ) -> Outcome {
        ShellModel::eplan_set_read(&mut self.shell, name, input, terms, read)
    }
}
