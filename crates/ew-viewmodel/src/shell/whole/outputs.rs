// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outputs area's face: what it offers the frame, the other areas and the window, one forward each through outputs'
//! lens (ADR-0035 amendment 5, decision 6, test 6).

use std::sync::Arc;

use ew_api::ew_jobs::Progress;
use ew_api::output::print::PrintSet;

use super::Whole;
use crate::shell::outputs;
use crate::shell::outputs::print::{PrintDialog, PrintEnd, PrintRequest};

impl Whole {
    /// outputs' `print_dialog`.
    pub fn print_dialog(&self) -> Option<&PrintDialog> {
        self.lens::<outputs::State>().print_dialog()
    }
    /// outputs' `print_set`.
    pub fn print_set(&self) -> Option<&Arc<PrintSet>> {
        self.lens::<outputs::State>().print_set()
    }
    /// outputs' `print_progress`.
    pub fn print_progress(&self) -> Option<Progress> {
        self.lens::<outputs::State>().print_progress()
    }
    /// outputs' `print_waits`.
    pub fn print_waits(&self) -> bool {
        self.lens::<outputs::State>().print_waits()
    }
    /// outputs' `take_print_request`.
    pub fn take_print_request(&mut self) -> Option<PrintRequest> {
        self.lens_mut::<outputs::State>().take_print_request()
    }
    /// outputs' `print_done`.
    pub fn print_done(&mut self, end: PrintEnd) {
        self.lens_mut::<outputs::State>().print_done(end)
    }
    /// outputs' `wait_print`.
    pub fn wait_print(&mut self) {
        self.lens_mut::<outputs::State>().wait_print()
    }
    /// outputs' `take_print_end`.
    pub fn take_print_end(&mut self, generation: u64) -> bool {
        self.lens_mut::<outputs::State>().take_print_end(generation)
    }
    /// outputs' `print_page_text`.
    pub fn print_page_text(&self) -> Option<String> {
        self.lens::<outputs::State>().print_page_text()
    }
    /// outputs' `print_progress_text`.
    pub fn print_progress_text(&self) -> Option<String> {
        self.lens::<outputs::State>().print_progress_text()
    }
    /// outputs' `print_disabled_reason`.
    pub fn print_disabled_reason(&self) -> Option<String> {
        self.lens::<outputs::State>().print_disabled_reason()
    }
    /// outputs' `poll_print`.
    pub(in crate::shell) fn poll_print(&mut self) {
        self.lens_mut::<outputs::State>().poll_print()
    }
    /// outputs' `package_dialog_shown`.
    pub(in crate::shell) fn package_dialog_shown(&self) -> bool {
        self.lens::<outputs::State>().package_dialog_shown()
    }
}
