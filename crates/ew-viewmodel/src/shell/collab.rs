// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The collaboration state the frame holds (`Frame::collab`): the cloud environment, the merge driver's status and the
//! banner of a state that holds, which the window's banner shows under a message. The start area polls and sets them
//! (`shell/start/external.rs`).

use std::path::PathBuf;

use super::said::Banner;

/// The collaboration state of the shell.
#[derive(Default)]
pub(crate) struct CollabState {
    /// The environment the cloud detection reads, set by a test (a debug build's); `None`: the process's.
    pub(crate) cloud_env: Option<Vec<(String, std::ffi::OsString)>>,
    /// The `ew` executable `git.setup` configures, set by a test; `None`: the one beside this program.
    pub(crate) ew_exe: Option<PathBuf>,
    /// Whether the open project is in a git worktree whose git configuration has no merge driver.
    pub(crate) driver_missing: bool,
    /// The banner of a state that holds ([`ShellModel::refresh_state_banner`](super::ShellModel::refresh_state_banner)): saves held by a change on disk, or the
    /// cloud-synced folder. It shows under a message banner and stays while its state holds.
    pub(crate) state_banner: Option<Banner>,
    /// Whether the user dismissed the cloud folder's banner (until the next open).
    pub(crate) cloud_dismissed: bool,
    /// The damaged library copy that made the project of this epoch read-only, kept from its open: its banner
    /// is a state banner and stays while the project is open (W52 F7).
    pub(crate) damaged: Option<(u64, ew_api::DamagedCopy)>,
    /// Whether the collision dialog of the held change was shown: a poll opens it once, never over another dialog and
    /// never again after Decide later (a refused save opens it again).
    pub(crate) collisions_shown: bool,
    /// The migration chain the shell's stores open with, set by a test (a debug build's); `None`: the shipped one.
    pub(crate) migrations: Option<&'static ew_api::Migrations>,
    /// The released formats the shell's stores save with, set by a test (a debug build's); `None`: the shipped list.
    pub(crate) released: Option<&'static [&'static str]>,
}
