// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outputs area's state: the fields of the shell that only the files of this folder name.

use super::package::PackageDialog;
use super::print::PrintState;
use crate::shell::Dialog;

/// The fields of the shell that only the outputs area reads and writes (`ShellModel::outputs`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// The Labels… or Package… dialog under the Label file… form, shown again when the form's Apply succeeds.
    pub(in crate::shell::outputs) labels_under: Option<Box<Dialog>>,
    /// The print pre-dialog's build, its built set and the print request for the window.
    pub(in crate::shell::outputs) print: PrintState,
    /// The package dialog a fix of one of its findings left for the fix's card, with the project epoch it was opened
    /// on, which opens again once that card is gone ([`crate::shell::ShellModel::return_to_package`]).
    pub(in crate::shell::outputs) package_after_fix: Option<(u64, PackageDialog)>,
}
