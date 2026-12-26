// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages area: the structure, the frames, the title blocks and the revisions.

// The dialog and the card this area alone opens, held by `Dialog::Pages` and `CardOrigin::Pages`.
pub mod dialogs;
// Copy pages… (doc 06 §3.6).
mod page_copy;
// Delete on navigator rows, as its card.
mod page_delete;
mod structure;
// A location's layout, for the menus.
pub(in crate::shell) use structure::layout_space_at;
pub mod text_styles;
mod title_block;
// Edit frame: the frame and its title block changed on the page (doc 09 §3.9).
pub mod frame_edit;
// List columns… and Rows of your own… of the list on show (doc 09 §3.8).
mod list_look;
mod revision;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
