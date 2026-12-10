// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet area: the layout and its tools.

// The cards this area alone opens, held by `CardOrigin::Cabinet`.
pub mod dialogs;
// The sections of the describe text that read this area alone.
mod describe;
// Placing on a panel page.
pub(in crate::shell) mod layout;
// Surface…: the page of a face of a cabinet.
pub(in crate::shell) mod surfaces;
// The holes of a surface: Add hole here… and Hole tables
pub(in crate::shell) mod features;
// Output ▸ Workshop ▸ Drilling… (doc 13 §9).
mod drilling;
// Arrange and route: its preview card and the page it shows.
mod arrange;
// Route on a panel page: the card of a cabinet's plan (doc 12 §12.5)
#[allow(clippy::module_inception)] // the unit has the area's name: shell/cabinet/cabinet.rs
mod cabinet;
pub use cabinet::{CabinetCard, CabinetMarks, DuctPieceMark};
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
