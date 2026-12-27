// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The revision dialogs' view state, which the frame holds in `Frame::revision`, and the step type it names (ADR-0035
//! amendment 5, decision 6, test 5). What the dialogs do, their actions, is pages'.

use ew_api::IncompleteRelease;
use ew_api::checks::IntegrityItem;

/// The revision dialogs' view state.
#[derive(Default)]
pub(crate) struct RevisionState {
    /// The integrity findings of opening the project (the gate joins them, as `ew check` does).
    pub(in crate::shell) integrity: Vec<IntegrityItem>,
    /// The open dialog's revision label (its title names it).
    pub(crate) label: String,
    /// The open dialog's paragraphs (at most three).
    pub(crate) body: Vec<String>,
    /// The list under the paragraphs: the gate's findings or the release's steps.
    pub(crate) list: Vec<String>,
    /// Whether the open dialog cannot be confirmed (the gate blocks, or cannot run): it shows Close only.
    pub(crate) blocked: bool,
    /// The date the window passed with the action (`YYYY-MM-DD`; the shell never reads a clock).
    pub(in crate::shell) date: Option<String>,
    /// The incomplete release the open offer is about (the found archive's facts).
    pub(crate) incomplete: Option<IncompleteRelease>,
    /// The step a blocked dialog names and offers beside Close: Save for unsaved changes, Set revision author for a
    /// revision without one.
    pub(crate) step: Option<RevisionStep>,
}

/// The step a revision dialog that cannot go on offers, as it names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RevisionStep {
    /// "Save and continue": the gate reads the saved project, and it is not saved.
    Save,
    /// "Set revision author…": the revision has no author yet.
    SetAuthor,
}

impl RevisionState {
    /// The integrity findings of opening the project, which the release check joins (the gate, the package).
    pub(crate) fn integrity(&self) -> &[IntegrityItem] {
        &self.integrity
    }
}

impl std::fmt::Debug for RevisionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevisionState")
            .field("label", &self.label)
            .field("blocked", &self.blocked)
            .finish_non_exhaustive()
    }
}
