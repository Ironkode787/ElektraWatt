// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plc area's face: what it offers the frame, the other areas and the window, one forward each (ADR-0035
//! amendment 5, decision 6). Until plc is converted, a forward goes through `ShellModel`.

use std::path::PathBuf;

use ew_api::plc_exchange::PlcImport;

use super::Whole;
use crate::shell::{Outcome, ShellModel};

impl Whole {
    /// [`ShellModel::plc_import_read`]: the end of a PLC import's read, which its job hands back.
    pub(in crate::shell) fn plc_import_read(
        &mut self,
        path: PathBuf,
        file: String,
        complete: bool,
        import: Result<Result<PlcImport, String>, Outcome>,
    ) -> Outcome {
        ShellModel::plc_import_read(&mut self.shell, path, file, complete, import)
    }
}
