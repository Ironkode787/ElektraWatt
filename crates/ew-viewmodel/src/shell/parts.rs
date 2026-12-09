// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts area: the Parts navigator, the part dialog, the symbol editor, the macros and the stock.

#[allow(clippy::module_inception)] // the unit has the area's name: shell/parts/parts.rs
pub(in crate::shell) mod parts;
pub(in crate::shell) use parts::catalog_error_words;
pub use parts::{MapColumn, MapKind, PartsMap, row_changes, row_chip, row_reason, row_sentence};
pub mod stock;
pub mod symbol_editor;
// The Macros and Libraries navigators, Save as macro… and Make variable.
pub(in crate::shell) mod macros;
pub mod part_dialog;
pub mod parts_many;
pub mod parts_place;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
// The words of a macro variable's type and the part chooser's view.
mod words;
pub use words::{offer_view_words, var_type_word};
