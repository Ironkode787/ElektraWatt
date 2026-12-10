// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outputs area: the print, the package, the labels and the rework.

pub mod labels;
// The print pre-dialog.
pub mod print;
// Output ▸ Workshop ▸ Rework list….
pub mod rework;
// Output ▸ Workshop ▸ Package….
pub mod package;
// The dialogs outputs alone opens.
pub mod dialogs;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
