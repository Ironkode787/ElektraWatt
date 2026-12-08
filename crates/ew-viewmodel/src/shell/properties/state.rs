// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The properties area's state: the fields of the shell that only the files of this folder name.

use ew_api::output::Uuid;

/// The fields of the shell that only the properties area reads and writes (`ShellModel::properties`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// The key of the field of the project's own that the open Rename… form renames.
    pub(in crate::shell::properties) field_renamed: Option<String>,
    /// The connection point (`(function, idx, label)`) that the open Rename connection point… form renames.
    pub(in crate::shell::properties) cp_renamed: Option<(Uuid, u16, String)>,
}
