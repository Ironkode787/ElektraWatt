// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages area: the structure, the frames, the title blocks and the revisions.

// Copy pages… (doc 06 §3.6).
pub(in crate::shell) mod page_copy;
pub(in crate::shell) mod structure;
pub mod text_styles;
pub(in crate::shell) mod title_block;
// Edit frame: the frame and its title block changed on the page (doc 09 §3.9).
pub mod frame_edit;
// List columns… and Rows of your own… of the list on show (doc 09 §3.8).
pub(in crate::shell) mod list_look;
pub(in crate::shell) mod revision;
// The fields of the shell that only this area names.
mod state;
pub(in crate::shell) use state::State;
