// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The properties area: the sheet of the selected thing.

#[allow(clippy::module_inception)] // the unit has the area's name: shell/properties/properties.rs
pub(in crate::shell) mod properties;
// The fields of the project's own: their Properties rows, New field of your own…, Rename… and Remove (doc 09 §2.10).
pub mod own_fields;
// The fields of the shell that only this area names.
mod state;
pub(in crate::shell) use state::State;
