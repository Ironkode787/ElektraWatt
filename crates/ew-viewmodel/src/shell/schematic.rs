// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area: the drawing, the wiring and the drawing tools.

mod box_pins;
// The dialog schematic alone opens.
pub mod dialogs;
mod editing;
mod interruption;
mod terminals;
// Supply comes in here… on interruption points.
mod supply_in;
// The Draw tab's Supply: what comes in from the mains, as supply marks.
mod supply_place;
// The supply marks' Potential panel (H9).
pub(in crate::shell) mod supply_potential;
// The text and graphic tools' host duties.
pub(in crate::shell) mod drawing;
// G-PP triage row 7: Draw ▸ Bond.
pub(in crate::shell) mod bond;
// Draw ▸ Connect ▸ New cable… and Connect cores….
mod cables;
// Joining an existing device from the window.
mod join;
// The strip editor's row gestures.
mod strip_editor;
// A strip's accessories in the strip editor: Add accessory's form, their row menus.
pub(in crate::shell) mod strip_accessories;
// The fields of the shell that only this area names.
mod state;
pub(in crate::shell) use interruption::IpForms;
pub(crate) use state::State;
