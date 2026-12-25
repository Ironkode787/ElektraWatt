// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The schematic area: the drawing, the wiring and the drawing tools.

mod box_pins;
// The dialog schematic alone opens.
pub mod dialogs;
mod editing;
mod interruption;
mod terminals;
// What comes in here: the one form of Supply… and Supply comes in here….
mod supply_form;
// Supply comes in here… on terminals and interruption points.
mod supply_in;
// What it is… of an imported element.
mod element_function;
// The notice above the canvas tool bar while no supply reaches a protective device.
mod supply_notice;
// The Draw tab's Supply: its marks float on the pointer.
mod supply_place;
// The text and graphic tools' host duties.
pub(in crate::shell) mod drawing;
// G-PP triage row 7: Draw ▸ Bond.
pub(in crate::shell) mod bond;
// Draw ▸ Connect ▸ New cable… and Connect cores….
mod cables;
// Joining an existing device from the window.
mod join;
// The strip editor's row gestures.
pub(in crate::shell) mod strip_editor;
// A strip's accessories in the strip editor: Add accessory's form, their row menus.
mod strip_accessories;
// The fields of the shell that only this area names.
mod state;
pub(in crate::shell) use interruption::IpForms;
pub(crate) use state::State;
pub(in crate::shell) use terminals::asks_for_earth;
