// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts area: the Parts navigator, the part dialog, the symbol editor, the macros and the stock.

#[allow(clippy::module_inception)] // the unit has the area's name: shell/parts/parts.rs
mod parts;
pub use parts::{row_changes, row_chip, row_reason};
mod what_was_read;
pub use what_was_read::{ReadLine, project_stays, what_was_read};
pub mod stock;
pub mod symbol_editor;
// The sections of the describe text that read this area alone.
mod describe;
pub mod documents;
pub mod reader;
// The dialogs and the card this area alone opens, held by `Dialog::Parts` and `CardOrigin::Parts`.
pub mod dialogs;
// The Macros and Libraries navigators, Save as macro… and Make variable.
pub(in crate::shell) mod macros;
pub mod part_dialog;
mod parts_many;
pub mod parts_place;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
// The words of a macro variable's type and the part chooser's view.
mod words;
pub use words::{offer_view_words, var_type_word};
