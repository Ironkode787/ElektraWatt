// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages area's state: the fields of the shell that only the files of this folder name.

/// The fields of the shell that only the pages area reads and writes (`ShellModel::pages`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// The title block's cell whose Shows asked New field of your own…: the field made is given to it.
    pub(in crate::shell::pages) frame_field_cell: Option<usize>,
}
