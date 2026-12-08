// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start area's state: the fields of the shell that only the files of this folder name.

use super::recent::RecentLook;

/// The fields of the shell that only the start area reads and writes (`ShellModel::start`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// The look for the recent projects' folders and what it found (the start page's Not found line).
    pub(in crate::shell::start) recent_look: RecentLook,
}
