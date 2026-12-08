// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet area's state: the fields of the shell that only the files of this folder name.

use std::cell::RefCell;
use std::sync::Arc;

use super::cabinet::{MarksKey, SelectionMarks};

/// The fields of the shell that only the cabinet area reads and writes (`ShellModel::cabinet`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// What the selection shows on a panel page (the ways of its wires, a duct's fullest piece), kept for the revision,
    /// the page and the selection it was worked out for: once per change, not once per frame.
    pub(in crate::shell::cabinet) marks_cache: RefCell<Option<(MarksKey, Arc<SelectionMarks>)>>,
}
