// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts area's state: the fields of the shell that only the files of this folder name.

use super::macros::MacroState;
use super::part_dialog::Planned;
use crate::shell::symbol_document::Clipboard;

/// The fields of the shell that only the parts area reads and writes (`Areas::parts`).
#[derive(Default)]
pub(crate) struct State {
    /// How many parts Parts has opened: each opening's number, by which the window shows a part opened anew.
    pub(in crate::shell::parts) parts_opened: u64,
    pub(in crate::shell::parts) symbol_editor_generation: u64,
    /// What the symbol editor's Copy and Cut hold, from one draft to the next.
    pub(in crate::shell::parts) symbol_clipboard: Clipboard,
    /// The Macros navigator's detail and the variables of the next Save as macro….
    pub(in crate::shell::parts) macros: MacroState,
    /// What choosing the part dialog's active row changes ([`Planned`]), made anew at the end of every action where
    /// anything it reads has changed; `None` while no row of an open dialog is active.
    pub(in crate::shell::parts) part_plan: Option<Planned>,
    /// The open document ([`super::reader::Reader`]).
    pub(in crate::shell::parts) reader: Option<Box<super::reader::Reader>>,
}
