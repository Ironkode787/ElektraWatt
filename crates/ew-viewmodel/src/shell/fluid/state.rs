// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area's state: the fields of the shell that only the files of this folder name.

use ew_api::output::Uuid;

/// The fields of the shell that only the fluid area reads and writes (`Areas::fluid`).
#[derive(Default)]
pub(crate) struct State {
    /// The sensors Draw sensor… puts on the pointer one after another (doc 11 §3.4 rule 6), the one on the pointer
    /// first; empty while none waits.
    pub(super) drawing: Vec<Uuid>,
    /// How many sensors the run of [`State::drawing`] started with, which the HUD counts against ("2 of 12").
    pub(super) drawing_total: usize,
    /// The part Add sensors… used last, which its form offers first.
    pub(super) sensor_part: Option<Uuid>,
    /// What the open Add sensors… form adds, as the line under its part says it: each sensor's tag and position, else
    /// why it adds nothing, in words.
    pub(super) adds: Option<Result<Vec<(String, ew_api::Text)>, String>>,
    /// The Drive card's last column (doc 11 §7.1 rule 15): its actuator, speed part and sensor part stand first in the
    /// next card's lists, and its valve first for the next empty position of its terminal.
    pub(super) drive: Option<ew_api::commands::DriveValve>,
    /// The page view the Drive card moved (rule 15): its canvas group, its page, its view and the pane it had, back
    /// when the card closes.
    pub(super) drive_back: Option<(usize, Uuid, crate::canvas::Viewport, (f64, f64))>,
}
