// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area: the fluid work of the shell.

// The window's entries of the fluid commands.
#[allow(clippy::module_inception)] // the unit has the area's name: shell/fluid/fluid.rs
pub(in crate::shell) mod fluid;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
