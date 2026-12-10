// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area: the drawing, the wiring and the drawing tools.

pub(in crate::shell) mod box_pins;
// The dialog schematic alone opens.
pub mod dialogs;
pub(in crate::shell) mod editing;
pub(in crate::shell) mod interruption;
pub(in crate::shell) mod terminals;
// Supply comes in here… on interruption points.
pub(in crate::shell) mod supply_in;
// The Draw tab's Supply: what comes in from the mains, as supply marks.
pub(in crate::shell) mod supply_place;
// The supply marks' Potential panel (H9).
pub(in crate::shell) mod supply_potential;
// The text and graphic tools' host duties.
pub(in crate::shell) mod drawing;
// G-PP triage row 7: Draw ▸ Bond.
pub(in crate::shell) mod bond;
// Draw ▸ Connect ▸ New cable… and Connect cores….
pub(in crate::shell) mod cables;
// Joining an existing device from the window.
pub(in crate::shell) mod join;
// The strip editor's row gestures.
pub(in crate::shell) mod strip_editor;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
