// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start area's state: the fields of the shell that only the files of this folder name.

use std::path::PathBuf;

use super::onboarding::OnboardingState;
use super::recent::RecentLook;
use crate::shell::DocRequest;

/// The fields of the shell that only the start area reads and writes (`Areas::start`).
#[derive(Default)]
pub(crate) struct State {
    /// The look for the recent projects' folders and what it found (the start page's Not found line).
    pub(in crate::shell::start) recent_look: RecentLook,
    /// The first-run flow, the start-up offer and the company-standard wizard, on the heap.
    pub(in crate::shell::start) onboarding: Box<OnboardingState>,
    /// The documentation page F1 asked for and the window has not opened yet.
    pub(in crate::shell::start) doc_request: Option<DocRequest>,
    /// A project the window opens in a second window of the program (a tutorial's practice project), taken once.
    pub(in crate::shell::start) window_request: Option<PathBuf>,
    /// The target of the last documentation request, kept for `ui.describe`.
    pub(in crate::shell::start) last_help: Option<String>,
    /// Whether the application should end (after `app.quit`).
    pub(in crate::shell::start) quit: bool,
}
