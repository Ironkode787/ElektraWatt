// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area: the fluid work of the shell.

// The window's entries of the fluid commands.
#[allow(clippy::module_inception)] // the unit has the area's name: shell/fluid/fluid.rs
pub(in crate::shell) mod fluid;
// The dialogs fluid alone opens.
pub mod dialogs;
// The tube workshop: the Tube tool's card, Fluid settings…, a Fitting cell's list, Propose fittings….
mod tubes;
pub use tubes::{TubeCard, TubeEntry};
// The cylinder sensors' entries.
pub(in crate::shell) mod sensors;
// Drive a cylinder…: the Drive card, Next position, its ghost.
mod drive;
pub use drive::{DriveAt, DriveCard, DriveMarks, SENSOR_CHOICES, count_on};
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
